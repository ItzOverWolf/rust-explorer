"""Checks the parts that hand over to Windows: its right-click menu, Properties, opening files, dragging out, one window."""
import json, os, subprocess, time
from drive import EXE, S, check, do, finish, start, stop, until
from winlib import u, windows

T = S + '/shelltest'; W = T.replace('/', '\\'); DATA = S + '/data'
os.makedirs(T + '/box')
open(T + '/notes.txt', 'w').write('hello')
open(T + '/runme.cmd', 'w').write('@echo done> "%~dp0opened.txt"\r\n')
open(S + '/dropped in.txt', 'w').write('x')
saved = lambda: json.load(open(DATA + '/settings.json'))
popups = lambda: [x for x in windows(p.pid) if x[2] == '#32768']
properties = lambda: [x for x in windows(p.pid) if 'Properties' in x[1]]
KEYDOWN, ESC, CLOSE = 0x100, 0x1B, 0x10

p = start([W], settings={"view": "Details", "window": [1100, 700], "keep_tabs": True})
do('wait 700', 'type notes')
do('act windows'); m = until(popups); check('Windows right-click menu opens', m, windows(p.pid))
if m:
    time.sleep(.4)
    u.PostMessageW(m[0][0], KEYDOWN, ESC, 0); check('and closes with Esc', until(lambda: not popups()))
do('act properties'); m = until(properties); check('Properties opens', m and 'notes.txt' in m[0][1], windows(p.pid))
if m:
    u.PostMessageW(m[0][0], CLOSE, 0, 0); check('and closes', until(lambda: not properties()))
do('wait 900', 'type runme', 'key Enter'); check('opening a file runs it', until(lambda: os.path.exists(T + '/opened.txt')), os.listdir(T))
r = do('drop ' + S.replace('/', '\\') + '\\dropped in.txt', 'wait 700')
check('a file dropped in is copied here', os.path.exists(T + '/dropped in.txt') and os.path.exists(S + '/dropped in.txt'), (os.listdir(T), r['toast']))
y = 181.5 + 31 * r['items'].index('notes.txt')
r = do(f'move 400 {y}', 'press', f'move 420 {y + 20}', 'move 600 400', 'move 800 -60', 'release', 'wait 700')
check('dragging out of the window survives (called off by the test)', not r['drag'] and os.path.exists(T + '/notes.txt'), r)
r = do('key F5', 'key ctrl+T', 'wait 200'); check('and the app still responds', len(r['tabs']) == 2, r)
r = do('act bin', 'wait 900'); check('Recycle Bin opens', r['place'] == '::bin' and r['count'] == r['bin'], (r['place'], r['count'], r['bin']))
r = do('act linux', 'wait 300'); check('Linux page opens', r['place'] == '::linux', (r['place'], r['items']))
q = subprocess.run([EXE, W + '\\box'], env=dict(os.environ, RUST_EXPLORER_DATA=DATA, RUST_EXPLORER_JOIN='1'), timeout=10)
r = do('wait 300'); check('a second start reuses the open window', q.returncode == 0 and r['place'].endswith('box') and len(r['tabs']) == 3, r['tabs'])
code = stop(); check('closes cleanly', code == 0, code)
a = saved(); check('remembers tabs', len(a['tabs']) == 3 and a['tabs'][-1] != '', a['tabs'])
p = start(); r = do('wait 600'); check('opens the same tabs again, behind Home', r['tabs'] == ['::home', *a['tabs']] and r['tab'] == 0, r['tabs'])
check('search is ready at once from the saved copy', r['index'] > 1000, r['index'])
stop(); check('window size stays the same between runs', a['window'] == saved()['window'], (a['window'], saved()['window']))
check('no crash log', not os.path.exists(DATA + '/crash.txt'))
finish()
