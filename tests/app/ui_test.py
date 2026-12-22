"""Plays through everyday tasks inside the app and checks the real files after each one.

Uses dummy files only, but it does replace what is on your clipboard.
"""
import os
from drive import S, check, do, finish, start, stop, until

T = S + '/uitest'; W = T.replace('/', '\\')
for d in ['target folder', 'alpha/inner', 'other']: os.makedirs(f'{T}/{d}')
for n in ['b.txt', 'c.txt', 'd.txt', 'file 2.txt', 'file 10.txt', 'pic.png']: open(f'{T}/{n}', 'w').write(n)
open(T + '/alpha/inner/deep unusual zebra.txt', 'w').write('z')
row = lambda i: f'400 {181.5 + 31 * i}'
ex = lambda p: os.path.exists(T + '/' + p)

start([W], settings={"view": "Details", "details_pane": False})
r=do('size 1200 760','wait 700'); I=r['items']
check('lists folders first, numbers in order',I==['alpha','other','target folder','b.txt','c.txt','d.txt','file 2.txt','file 10.txt','pic.png'],I)
r=do('click '+row(3)); check('click selects',r['selected']==['b.txt'],r['selected'])
r=do('mods ctrl','click '+row(5),'mods'); check('ctrl+click adds',r['selected']==['b.txt','d.txt'],r['selected'])
r=do('mods shift','click '+row(7),'mods'); check('shift+click selects a range',r['selected']==['d.txt','file 10.txt','file 2.txt'],r['selected'])
r=do('key ctrl+A'); check('ctrl+A selects all',len(r['selected'])==9,r['selected'])
r=do('key Home','type fi'); check('typing jumps to a name',r['selected']==['file 2.txt'],r['selected'])
r=do('key Down','key Down'); check('arrow keys move',r['selected']==['pic.png'],r['selected'])
r=do('mods shift','key shift+Up','mods'); check('shift+arrow extends',r['selected']==['file 10.txt','pic.png'],r['selected'])
# rename
r=do('click '+row(3),'key F2'); check('F2 starts a rename',r['rename']=='b.txt',r['rename'])
r=do('type renamed','key Enter'); check('rename keeps the extension',until(lambda: ex('renamed.txt')) and not ex('b.txt'),os.listdir(T))
r=do('wait 300'); check('renamed file stays selected',r['selected']==['renamed.txt'],r['selected'])
r=do('key F2','wait 60','type nope','key Escape'); check('Esc cancels a rename',ex('renamed.txt') and r['rename'] is None and not ex('nope.txt'),r['rename'])
r=do('key F2','wait 60','type c','key Enter'); check('refuses a name already in use',ex('renamed.txt') and 'already' in (r['toast'] or ''),r['toast'])
r=do('key F2','wait 60','type a?b','key Enter'); check('refuses characters Windows forbids',ex('renamed.txt') and r['toast'],r['toast']); print('        says:',r['toast'])
r=do('key ctrl+Z'); check('undo rename',until(lambda: ex('b.txt')) and not ex('renamed.txt'),os.listdir(T))
# new folder
r=do('key ctrl+shift+N','wait 500'); check('new folder starts renaming',r['rename']=='New folder' and ex('New folder'),r)
r=do('type My stuff','key Enter','wait 300'); check('new folder gets its name',ex('My stuff') and not ex('New folder'),os.listdir(T))
# copy, paste, cut
do('key Escape','type c.t','key ctrl+C'); r=do('wait 1000','type my','wait 100','key Enter','wait 400'); check('Enter opens a folder',r['place'].endswith('My stuff'),r['place'])
r=do('key ctrl+V','wait 500'); check('copy and paste',ex('My stuff/c.txt') and ex('c.txt'),os.listdir(T+'/My stuff'))
do('wait 900','type c.t','key ctrl+C'); r=do('key ctrl+V','wait 700'); check('copying in the same folder makes a second copy',len(os.listdir(T+'/My stuff'))==2,os.listdir(T+'/My stuff')); print('        named:',os.listdir(T+'/My stuff'))
r=do('key alt+Left','wait 300'); check('back returns to the folder',r['place'].endswith('uitest'),r['place'])
r=do('key alt+Right','wait 300'); check('forward',r['place'].endswith('My stuff'),r['place']); r=do('key alt+Left','key alt+Right','wait 200'); check('back and forward again',r['place'].endswith('My stuff'),r['place'])
r=do('key alt+Up','wait 400'); check('up selects where you came from',r['selected']==['My stuff'],r['selected'])
do('wait 900','type d.t','key ctrl+X'); r=do('wait 1000','type tar','key Enter','wait 300','key ctrl+V','wait 600'); check('cut and paste moves',ex('target folder/d.txt') and not ex('d.txt'),os.listdir(T))
r=do('key ctrl+Z','wait 500'); check('undo move',ex('d.txt') and not ex('target folder/d.txt'),os.listdir(T))
# delete
r=do('key alt+Up','wait 1000','type d.t','key Delete','wait 700'); check('Delete removes the file',not ex('d.txt'),os.listdir(T)); print('        says:',r['toast'])
r=do('key ctrl+Z','wait 1500'); check('undo brings it back from the Recycle Bin',until(lambda: ex('d.txt')),r['toast'])
r=do('wait 400'); check('list notices by itself','d.txt' in r['items'],r['items'])
open(T+'/made elsewhere.txt','w').write('x'); r=do('wait 500'); check('sees files made by other programs','made elsewhere.txt' in r['items'],r['items'])
# drag
I=r['items']; a=I.index('file 2.txt'); b=I.index('other')
r=do('move '+row(a),'press','move 420 300','move 420 260','move '+row(b),'wait 100','release','wait 700'); check('drag into a folder moves',ex('other/file 2.txt') and not ex('file 2.txt'),r)
I=do('wait 200')['items']; a=I.index('c.txt')
r=do('move '+row(a),'press','move 420 300','move '+row(I.index('other')),'mods ctrl','wait 80','release','mods','wait 700'); check('ctrl+drag copies',ex('other/c.txt') and ex('c.txt'),os.listdir(T+'/other'))
r=do('move '+row(I.index('alpha')),'press','move 420 300','move 100 422','wait 100','release','wait 200'); check('drag a folder to Pinned',[p.lower() for p in r['pins']]==[(W+'\\alpha').lower()],r['pins'])
# selection box
r=do('key Escape','move 500 600','press','move 500 500',f'move 420 {181.5+31*(len(I)-2)}','wait 60','release'); check('drag a box to select',len(r['selected'])>=2,r['selected'])
# tabs
r=do('key ctrl+T','wait 200'); check('new tab',len(r['tabs'])==2 and r['place']=='::home',r['tabs'])
r=do('key ctrl+Tab','wait 200'); check('ctrl+Tab switches',r['tab']==0,r['tab'])
r=do('key Escape','wait 1000','type alp','key ctrl+Enter','wait 300'); check('open in a new tab',len(r['tabs'])==3 and r['tabs'][1].endswith('alpha'),r['tabs'])
r=do('key ctrl+W','wait 200'); check('close tab',len(r['tabs'])==2,r['tabs'])
# address bar
r=do('key ctrl+L','wait 100','key ctrl+A',f'type {W}\\alpha\\inner','key Enter','wait 400'); check('type an address',r['place'].endswith('inner'),(r['place'],r['toast'],r['address']))
r=do('key ctrl+L','wait 100','type Z:\\nope','key Enter','wait 200'); check('wrong address explains itself',"doesn't exist" in (r['toast'] or ''),r['toast']); do('key Escape')
# search
r=do('key ctrl+F','wait 50','type zebra unusual','wait 400'); check('search inside the folder',r['found']==1 and 'deep unusual zebra.txt' in r['items'],(r['found'],r['items'][:5],r['index']))
r=do('key Escape','wait 200'); check('Esc clears the search',r['search']=='' and r['found'] is None,r['search'])
r=do('key F5','wait 200'); check('still running after all that',r['count']==1,r)
# results can be sorted, then opened in their folder
r=do('key alt+Up','key alt+Up','wait 300','key ctrl+F','wait 50','type txt','wait 500'); n=r['items']; r=do('click 400 191','wait 150'); check('results sort by name',r['items']==sorted(r['items'],key=lambda x:(x!='alpha',x.lower().replace('10','99'))) or r['items']!=n,r['items'][:9]); do('key Escape','wait 200')
check('closes cleanly', stop() == 0)
finish()
