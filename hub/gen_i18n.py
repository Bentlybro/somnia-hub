raise SystemExit("OBSOLETE: this regenerates src/i18n_data.rs from the old Tauri dictionary and DESTROYS every key added since. Edit src/i18n_data.rs directly.")
import re

s = open('../app/src/i18n.ts', encoding='utf8').read()
en_start = s.index('const en = {')
ja_start = s.index('const ja')
pat = re.compile(r'"([A-Za-z0-9_.]+)":\s*"((?:[^"\\]|\\.)*)"')


def pairs(b):
    return pat.findall(b)


en = pairs(s[en_start:ja_start])
ja = pairs(s[ja_start:])
print(len(en), len(ja), set(k for k, _ in en) ^ set(k for k, _ in ja))


def emit(name, ps):
    seen = {}
    for k, v in ps:
        seen[k] = v
    out = f"pub static {name}: &[(&str, &str)] = &[\n"
    for k, v in seen.items():
        out += f'    ("{k}", "{v}"),\n'
    return out + "];\n"


en += [("downloads.clear", "Clear finished"), ("common.ok", "OK"), ("common.yes", "Yes"), ("sev.error", "Error"), ("sev.warn", "Warning"), ("sev.info", "Note")]
ja += [("downloads.clear", "完了を消去"), ("common.ok", "OK"), ("common.yes", "はい"), ("sev.error", "エラー"), ("sev.warn", "警告"), ("sev.info", "メモ")]
en += [('pkg.reg.hint', 'A scoped registry only serves packages whose names start with one of its scopes. Credentials for private registries are set in the card below.'), ('pkg.auth.title', 'Private registry credentials'), ('pkg.auth.hint', 'Saved to %USERPROFILE%\\\\.upmconfig.toml in plain text, the same file Unity reads, so Unity can resolve these packages too. Use a token with read-only access where possible.'), ('pkg.auth.set', 'Set credentials'), ('pkg.auth.stored', 'Credentials saved'), ('pkg.auth.token', 'Access token'), ('pkg.auth.basic', 'Username & password'), ('pkg.auth.user', 'Username'), ('pkg.auth.pass', 'Password'), ('pkg.auth.save', 'Save credentials'), ('pkg.auth.remove', 'Remove credentials'), ('pkg.auth.saved', 'Credentials saved.'), ('pkg.auth.removed', 'Credentials removed.'), ('err.auth_required', 'The registry rejected the request (401/403). Set valid credentials under Registries.'), ('err.bad_credential', 'Invalid credentials: empty, or contains control characters (or a colon in the username).')]
ja += [('pkg.reg.hint', 'スコープ付きレジストリは、名前がスコープで始まるパッケージだけを提供します。private レジストリの認証情報は下のカードで設定します。'), ('pkg.auth.title', 'private レジストリの認証情報'), ('pkg.auth.hint', 'Unity が読むのと同じ %USERPROFILE%\\\\.upmconfig.toml に平文で保存します（Unity 側でも解決できます）。可能なら読み取り専用のトークンを使ってください。'), ('pkg.auth.set', '認証情報を設定'), ('pkg.auth.stored', '認証情報あり'), ('pkg.auth.token', 'アクセストークン'), ('pkg.auth.basic', 'ユーザー名とパスワード'), ('pkg.auth.user', 'ユーザー名'), ('pkg.auth.pass', 'パスワード'), ('pkg.auth.save', '認証情報を保存'), ('pkg.auth.remove', '認証情報を削除'), ('pkg.auth.saved', '認証情報を保存しました。'), ('pkg.auth.removed', '認証情報を削除しました。'), ('err.auth_required', 'レジストリに拒否されました（401/403）。「レジストリ」タブで正しい認証情報を設定してください。'), ('err.bad_credential', '認証情報が不正です（空、制御文字を含む、またはユーザー名にコロン）。')]
open('src/i18n_data.rs', 'w', encoding='utf8').write(
    "// Generated from the former frontend dictionary. Keys are shared by both languages.\n"
    + emit("EN", en) + emit("JA", ja))
