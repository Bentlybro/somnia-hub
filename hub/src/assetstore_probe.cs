// Written by Somnia Hub into its own throwaway project; never into a user project.
// Asks the signed-in Editor whether the supported assets are among this account's purchases. The Editor signs the
// request itself: no token is read, written or logged, and nothing about other purchases is kept.
// Uses internal Package Manager types, so another Unity version may answer "error".
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using UnityEditor;

public static class SomniaOwnership
{
    const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.FlattenHierarchy;

    static object Member(object o, string name)
    {
        var f = o.GetType().GetField(name, All);
        return f != null ? f.GetValue(o) : o.GetType().GetProperty(name, All).GetValue(o);
    }

    public static void Run()
    {
        var output = Environment.GetEnvironmentVariable("SOMNIA_OWNERSHIP_OUT");
        var wanted = Environment.GetEnvironmentVariable("SOMNIA_ASSETS").Split(';').Select(a => a.Split('|')).ToArray();
        var lines = new List<string>();
        var start = DateTime.UtcNow;
        var asked = false;
        Action<string> finish = error =>
        {
            if (error != null) lines.Add("error " + error);
            File.WriteAllLines(output, lines);
            EditorApplication.Exit(0);
        };
        EditorApplication.update += () =>
        {
            var seconds = (DateTime.UtcNow - start).TotalSeconds;
            if (seconds > 120) { finish(asked ? "no_answer" : "signed_out"); return; }
            if (asked || seconds < 3) return;
            try
            {
                var types = AppDomain.CurrentDomain.GetAssemblies().SelectMany(a => { try { return a.GetTypes(); } catch (ReflectionTypeLoadException e) { return e.Types.Where(t => t != null).ToArray(); } }).ToArray();
                Func<string, Type> find = n => types.First(t => t.Name == n && t.Namespace != null && t.Namespace.StartsWith("UnityEditor"));
                var connect = find("UnityConnect");
                if (!(bool)connect.GetProperty("loggedIn", All).GetValue(connect.GetProperty("instance", All).GetValue(null))) return;
                asked = true;
                var container = find("ServicesContainer");
                var resolve = container.GetMethods(All).First(m => m.Name == "Resolve" && m.IsGenericMethodDefinition);
                var restType = find("IAssetStoreRestAPI");
                var api = resolve.MakeGenericMethod(restType).Invoke(container.GetProperty("instance", All).GetValue(null), null);
                var get = restType.GetMethod("GetPurchases");
                var argsCtor = find("PurchasesQueryArgs").GetConstructors(All).First(c => c.GetParameters().Length == 4);
                var left = wanted.Length;
                foreach (var asset in wanted)
                {
                    var id = long.Parse(asset[0]);
                    Action<object> done = result =>
                    {
                        var list = (IEnumerable)Member(result, "list");
                        lines.Add(id + " " + (list.Cast<object>().Any(p => Convert.ToInt64(Member(p, "productId")) == id) ? "true" : "false"));
                        if (--left == 0) finish(null);
                    };
                    Action<object> failed = _ => finish("store_refused");
                    get.Invoke(api, new object[] {
                        argsCtor.Invoke(new object[] { 0, 50, asset[1], null }),
                        Delegate.CreateDelegate(get.GetParameters()[1].ParameterType, done.Target, done.Method),
                        Delegate.CreateDelegate(get.GetParameters()[2].ParameterType, failed.Target, failed.Method),
                    });
                }
            }
            catch (Exception e)
            {
                finish("unsupported " + (e.InnerException ?? e).GetType().Name);
            }
        };
    }
}
