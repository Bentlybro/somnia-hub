// Written by Somnia Hub into its own throwaway project; never into a user project.
// Asks which of the supported assets the signed-in account has bought. Unity's CLI hands the Editor the sign-in
// and the Editor signs the request itself: this script reads, writes and logs no token, and keeps nothing about
// other purchases. Uses internal Package Manager types, so another Unity version may answer "error".
// Run it in batch mode without -quit: the requests only advance while the Editor's own loop is running.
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
        var owned = new Dictionary<long, bool>();
        var start = DateTime.UtcNow;
        var next = 5.0;
        var refused = false;
        Action<string> finish = error =>
        {
            var lines = error != null ? new[] { "error " + error } : owned.Select(p => p.Key + (p.Value ? " true" : " false")).ToArray();
            // the app waits for this file, so it must appear complete
            File.WriteAllLines(output + ".tmp", lines);
            File.Move(output + ".tmp", output);
            EditorApplication.Exit(0);
        };
        EditorApplication.update += () =>
        {
            var seconds = (DateTime.UtcNow - start).TotalSeconds;
            if (owned.Count == wanted.Length) { finish(null); return; }
            if (seconds > 90)
            {
                var signedIn = Environment.GetCommandLineArgs().Contains("-accessToken");
                finish(!signedIn ? "signed_out" : refused ? "store_refused" : "no_answer");
                return;
            }
            if (seconds < next) return;
            next = seconds + 20; // ask again if the sign-in was not ready yet
            try
            {
                var types = AppDomain.CurrentDomain.GetAssemblies().SelectMany(a => { try { return a.GetTypes(); } catch (ReflectionTypeLoadException e) { return e.Types.Where(t => t != null).ToArray(); } }).ToArray();
                Func<string, Type> find = n => types.First(t => t.Name == n && t.Namespace != null && t.Namespace.StartsWith("UnityEditor"));
                var container = find("ServicesContainer");
                var resolve = container.GetMethods(All).First(m => m.Name == "Resolve" && m.IsGenericMethodDefinition);
                var restType = find("IAssetStoreRestAPI");
                var api = resolve.MakeGenericMethod(restType).Invoke(container.GetProperty("instance", All).GetValue(null), null);
                var get = restType.GetMethod("GetPurchases");
                var argsCtor = find("PurchasesQueryArgs").GetConstructors(All).First(c => c.GetParameters().Length == 4);
                // not UnityConnect.loggedIn: it stays false in batch mode although the request works
                foreach (var asset in wanted)
                {
                    var id = long.Parse(asset[0]);
                    Action<object> done = result =>
                    {
                        var list = (IEnumerable)Member(result, "list");
                        owned[id] = list.Cast<object>().Any(p => Convert.ToInt64(Member(p, "productId")) == id);
                    };
                    Action<object> failed = _ => refused = true;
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
