"""Opens websites in Safari of an iPhone simulator and takes pictures. For .github/workflows/iphone.yml, on a Mac.
Each line of the list: a name, an address, and places to tap one after another, such as 16,20."""
import base64, json, sys, time, urllib.request
from pathlib import Path

out = Path(sys.argv[2]); out.mkdir(exist_ok=True)
def call(method, path, body=None):
    r = urllib.request.Request("http://localhost:4567" + path, method=method, data=None if body is None else json.dumps(body).encode(), headers={"Content-Type": "application/json"})
    try:
        return json.load(urllib.request.urlopen(r, timeout=180))["value"]
    except urllib.error.HTTPError as e:
        raise RuntimeError(e.read().decode()[:400])
WATCH = """window.__bad ??= []; if (!window.__on) { window.__on = 1;
  addEventListener('error', e => __bad.push(String(e.message))); addEventListener('unhandledrejection', e => __bad.push(String(e.reason)));
  for (const k of ['error', 'warn']) { const o = console[k]; console[k] = (...a) => { __bad.push(k + ': ' + a.join(' ').slice(0, 300)); o(...a) } } }"""
STATE = """const n = document.getElementById('note'), c = document.querySelector('canvas');
  return { note: n && !n.hidden ? n.textContent.trim().slice(0, 200) : '', canvas: c && [c.width, c.height, c.clientWidth, c.clientHeight], win: [innerWidth, innerHeight, devicePixelRatio], wide: document.documentElement.scrollWidth,
    focus: document.activeElement?.tagName, bad: window.__bad ?? [] }"""
sid = call("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "Safari", "platformName": "iOS", "safari:useSimulator": True, "safari:deviceType": "iPhone"}}})
print(json.dumps(sid["capabilities"])[:600])
s = "/session/" + sid["sessionId"]
run = lambda js: call("POST", s + "/execute/sync", {"script": js, "args": []})
def shot(name): (out / (name + ".png")).write_bytes(base64.b64decode(call("GET", s + "/screenshot")))
def tap(x, y):
    finger = [{"type": "pointerMove", "duration": 0, "x": x, "y": y}, {"type": "pointerDown", "button": 0}, {"type": "pause", "duration": 80}, {"type": "pointerUp", "button": 0}]
    call("POST", s + "/actions", {"actions": [{"type": "pointer", "id": "f", "parameters": {"pointerType": "touch"}, "actions": finger}]})
broken = 0
for line in Path(sys.argv[1]).read_text().splitlines():
    if not line.strip(): continue
    name, url, *taps = line.split()
    try:
        call("POST", s + "/url", {"url": url})
        run(WATCH)
        for _ in range(20):
            time.sleep(1)
            if not run(STATE)["note"]: break
        time.sleep(2)
        shot(name + "-0")
        state = [run(STATE)]
        for i, t in enumerate(taps):
            tap(*map(int, t.split(","))); time.sleep(1.5); shot(f"{name}-{i + 1}"); state.append(run(STATE))
        broken += bool(state[-1]["note"])
        print(name, json.dumps(state))
    except Exception as e:
        broken += 1
        print(name, "FAILED", e)
call("DELETE", s)
sys.exit(bool(broken))
