"""Opens websites in Safari of an iPhone simulator and takes pictures. For .github/workflows/iphone.yml, on a Mac.
Each line of the list: a name, an address, and places to tap one after another, such as 16,20.
With ~ before a place, the page gets the touch from a script instead of the simulator's finger, which may let go too late."""
import json, subprocess, sys, time, urllib.request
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
  for (const k of ['error', 'warn']) { const o = console[k]; console[k] = (...a) => { __bad.push(k + ': ' + a.join(' ').slice(0, 300)); o(...a) } }
  window.__ev = []; for (const k of ['pointerdown', 'pointerup', 'pointercancel', 'touchstart', 'touchend', 'touchcancel', 'mousedown', 'mouseup', 'click'])
    addEventListener(k, e => { const t = e.changedTouches?.[0] ?? e; __ev.push(k + '@' + Math.round(t.clientX) + ',' + Math.round(t.clientY) + ' ' + Math.round(e.timeStamp)) }, true) }"""
STATE = """const n = document.getElementById('note'), c = document.querySelector('canvas');
  return { note: n && !n.hidden ? n.textContent.trim().slice(0, 200) : '', canvas: c && [c.width, c.height, c.clientWidth, c.clientHeight], win: [innerWidth, innerHeight, devicePixelRatio], wide: document.documentElement.scrollWidth,
    focus: document.activeElement?.tagName, bad: window.__bad ?? [] }"""
def begin():
    global s
    sid = call("POST", "/session", {"capabilities": {"alwaysMatch": {"browserName": "Safari", "platformName": "iOS", "safari:useSimulator": True, "safari:deviceType": "iPhone"}}})
    s = "/session/" + sid["sessionId"]
    return sid["capabilities"]
def end():
    try: call("DELETE", s)
    except Exception: pass
run = lambda js: call("POST", s + "/execute/sync", {"script": js, "args": []})
# The whole screen, as people see it. Pictures by the browser leave out what the GPU draws.
def shot(name): subprocess.run(["xcrun", "simctl", "io", "booted", "screenshot", str(out / (name + ".png"))], check=True, capture_output=True)
def tap(x, y):
    # Down and up in calls of their own: in one call, the finger only let go when the next tap began.
    act = lambda *a: call("POST", s + "/actions", {"actions": [{"type": "pointer", "id": "f", "parameters": {"pointerType": "touch"}, "actions": list(a)}]})
    act({"type": "pointerMove", "duration": 0, "x": x, "y": y}, {"type": "pointerDown", "button": 0})
    act({"type": "pointerUp", "button": 0})
    call("DELETE", s + "/actions")
TOUCH = """const [x, y] = arguments, t = document.elementFromPoint(x, y);
  const f = new Touch({ identifier: 7, target: t, clientX: x, clientY: y, pageX: x, pageY: y, force: 1 });
  const go = (k, on) => t.dispatchEvent(new TouchEvent(k, { bubbles: true, cancelable: true, touches: on, targetTouches: on, changedTouches: [f] }));
  go('touchstart', [f]); setTimeout(() => go('touchend', []), 60); return t.tagName"""
def touch(x, y): call("POST", s + "/execute/sync", {"script": TOUCH, "args": [x, y]})
broken = 0
for n, line in enumerate(l for l in Path(sys.argv[1]).read_text().splitlines() if l.strip()):
    name, url, *taps = line.split()
    # A page that crashes must not take the next ones along.
    for again in range(3):
        try: c = begin(); break
        except Exception as e:
            print("Safari did not start:", str(e)[:120], flush=True)
            if again == 2: raise
            time.sleep(10)
    if n == 0: print(c["safari:deviceName"], c["safari:platformVersion"], c["browserVersion"])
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
            (touch if t[0] == "~" else tap)(*map(int, t.lstrip("~").split(","))); time.sleep(1.5); shot(f"{name}-{i + 1}"); state.append(run(STATE))
        broken += bool(state[-1]["note"] or state[-1]["bad"])
        print(name, json.dumps(state[-1])[:900], flush=True)
        if taps: print("    what arrived:", ", ".join(run("return window.__ev || []"))[:900], flush=True)
    except Exception as e:
        broken += 1
        print(name, "FAILED", e, flush=True)
    end()
sys.exit(bool(broken))
