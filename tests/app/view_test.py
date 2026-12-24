"""Checks where the app starts, and that each folder keeps its own icon size and layout."""
import json, os
from drive import S, check, do, finish, start, stop

T = S.replace('/', '\\') + '\\Looks'
A, B, C = (f'{T}\\{n}' for n in ('one', 'two', 'three'))
for d in (A, A + '\\inside', B, C):
    os.makedirs(d)
    for i in range(40):
        open(f'{d}\\picture {i}.txt', 'w').write('x')
saved = lambda: json.load(open(S + '/data/settings.json', encoding='utf8'))
notch = lambda *n, gap=350: do('move 600 400', 'mods ctrl', *[x for k in n for x in (f'wheel {k}', f'wait {gap}')], 'mods', 'wait 350')
to = lambda p: do('key ctrl+L', 'wait 100', 'key ctrl+A', f'type {p}', 'key Enter', 'wait 400')

# Settings the way version 0.1.0 left them: tabs reopened for everyone, one look for all folders.
start(settings={'view': 'Details', 'reopen_tabs': True, 'tabs': [A, B], 'window': [1100, 760]})
r = do('wait 500'); check('starts in Home, not in the last folder', r['tabs'] == ['::home'], r['tabs'])
r = to(A); check('the look from before stays', r['view'] == 'Details', r['view'])

r = notch(1); check('one notch is one step', r['view'] == 'List', r['view'])
r = notch(1); check('and the next one too', r['view'] == 'Medium', r['view'])
r = notch(1); check('icons grow a little at a time', r['view'] == '64', r['view'])
r = notch(1, 1, 1, gap=30); check('three quick notches are three steps', r['view'] == '110', r['view'])
r = notch(-1); check('back down one step', r['view'] == 'Large', r['view'])
r = notch(*[.25] * 4, gap=40); check('a touchpad needs a whole notch for a step', r['view'] == '110', r['view'])
r = notch(.25); check('and a light touch does nothing', r['view'] == '110', r['view'])
r = notch(*[1] * 12, gap=30); check('stops at the biggest', r['view'] == 'ExtraLarge', r['view'])
r = notch(-1, -1, gap=30); check('and comes back from there', r['view'] == '132', r['view'])
r = do('move 600 400', 'wheel -3', 'wait 500'); check('without Ctrl it scrolls', r['view'] == '132' and r['scroll'] > 50, (r['view'], r['scroll']))

r = to(B); check('another folder is not touched', r['view'] == 'Details', r['view'])
r = notch(1); check('and gets its own look', r['view'] == 'List', r['view'])
r = to(A); check('the first folder kept its size', r['view'] == '132', r['view'])
r = to(A + '\\inside'); check('a folder inside it is not touched', r['view'] == 'Details', r['view'])
r = to(A.upper()); check('capital letters make no difference', r['view'] == '132', r['view'])
r = do('key ctrl+F', 'wait 50', 'type picture', 'wait 500'); v = r['view']; r = notch(1); check('search results stay a list', v == r['view'] == 'Details', (v, r['view']))
r = do('key Escape', 'wait 300'); check('and do not change the folder', r['view'] == '132', r['view'])
do('key ctrl+T', 'wait 300'); notch(1, 1); r = to(C); check('nor does Home', r['view'] == 'Details', r['view'])

r = do('key alt+Up', 'wait 400', 'key Escape', 'type one', 'key F2', 'wait 100', 'type uno', 'key Enter', 'wait 700')
check('a renamed folder', 'uno' in r['items'], r['items'])
r = to(T + '\\uno'); check('keeps its size', r['view'] == '132', r['view'])
r = do('key alt+Up', 'wait 400', 'key ctrl+Z', 'wait 700'); check('undone', 'one' in r['items'], r['items'])
r = to(A); check('and still keeps it', r['view'] == '132', r['view'])

code = stop(); check('closes cleanly', code == 0, code)
s = saved(); check('saved by folder', s['folder_views'] == {A.lower(): '132', B.lower(): 'List'} and s['view'] == 'Details', s['folder_views'])
check('and no tabs, unless asked for', s['tabs'] == [], s['tabs'])
start(); r = do('wait 500'); check('starts in Home again', r['tabs'] == ['::home'], r['tabs'])
r = to(A); check('the size is still there', r['view'] == '132', r['view'])
r = to(C); check('and only there', r['view'] == 'Details', r['view'])
do('wait 900'); stop()

start([B], settings=dict(saved(), keep_tabs=True, tabs=[A, C])); r = do('wait 500')
check('a folder opens in front of reopened tabs', r['tabs'] == [A, C, B] and r['place'] == B, r['tabs'])
stop(); start(); r = do('wait 500'); check('with reopened tabs, Home is still in front', r['tabs'] == ['::home', A, C, B] and r['place'] == '::home', r['tabs'])
stop(); start(); r = do('wait 500'); check('and does not pile up', r['tabs'] == ['::home', A, C, B], r['tabs'])
stop(); check('no crash log', not os.path.exists(S + '/data/crash.txt'))
finish()
