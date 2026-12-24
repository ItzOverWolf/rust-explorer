"""Checks folders that come from outside: from Windows, from other programs, and "show in folder"."""
import ctypes as c, ctypes.wintypes as w, os, subprocess, threading, time, winreg
from drive import EXE, S, check, do, finish, start, stop, until

shell = c.OleDLL('shell32')
shell.SHParseDisplayName.argtypes = [w.LPCWSTR, c.c_void_p, c.POINTER(c.c_void_p), w.ULONG, c.c_void_p]
shell.SHOpenFolderAndSelectItems.argtypes = [c.c_void_p, w.UINT, c.c_void_p, w.DWORD]
c.windll.shell32.ILFindLastID.argtypes, c.windll.shell32.ILFindLastID.restype = [c.c_void_p], c.c_void_p


def pidl(path):
    p = c.c_void_p()
    shell.SHParseDisplayName(path, None, c.byref(p), 0, None)
    return p


def show_in_folder(folder, names):
    """What browsers do for "show in folder". Returns how long Windows took."""
    c.windll.ole32.CoInitializeEx(None, 2)
    t = time.time()
    files = [pidl(folder + '\\' + n) for n in names]
    last = (c.c_void_p * len(files))(*[c.windll.shell32.ILFindLastID(f) for f in files])
    shell.SHOpenFolderAndSelectItems(pidl(folder), len(files), last, 0)
    return time.time() - t


def signed_up():
    """How many folder windows Windows knows about."""
    return int(subprocess.check_output(['powershell', '-NoProfile', '-Command', '(New-Object -ComObject Shell.Application).Windows().Count']))


T = S.replace('/', '\\') + '\\Things'
known = signed_up()
os.makedirs(T + '\\Box')
os.makedirs(T + '\\Näme with späces')
for n in ('a.txt', 'b.txt', 'c.txt'):
    open(f'{T}\\{n}', 'w').write(n)
    open(f'{T}\\Box\\{n}', 'w').write(n)
env = dict(os.environ, RUST_EXPLORER_DATA=S + '/data', RUST_EXPLORER_JOIN='1')
opened = lambda *a: subprocess.run([EXE, *a], env=env, timeout=10).returncode == 0

os.makedirs(S + '/Begin'); os.chdir(S + '/Begin')
start([T], settings={'view': 'Details', 'window': [1100, 760]})
r = do('wait 500'); check('starts in the folder it was given', r['place'] == T, r['place'])
os.chdir('/')
try:
    os.rmdir(S + '/Begin')
except OSError as e:
    print(e)
check('it does not hold on to the folder it was started from', not os.path.exists(S + '/Begin'))
opened(T + '\\Box'); r = do('wait 200'); check('another folder gets its own tab', len(r['tabs']) == 2 and r['place'].endswith('Box'), r['tabs'])
opened(T.upper()); r = do('wait 200'); check('a folder that is already open is reused', len(r['tabs']) == 2 and r['tab'] == 0, r['tabs'])
opened(T + '\\Näme with späces'); r = do('wait 200'); check('spaces and accents are fine', r['place'].endswith('Näme with späces'), r['place'])
subprocess.run(f'"{EXE}" "C:\\"', env=env, timeout=10)
r = do('wait 300'); check('a drive the way Windows writes it', r['place'] == 'C:\\', r['place'])
opened(); r = do('wait 200'); check('without a folder it shows Home', r['place'] == '::home', r['place'])
n = len(r['tabs']); opened(); r = do('wait 200'); check('and only one Home', len(r['tabs']) == n, r['tabs'])
opened(T + '\\not here'); r = do('wait 200'); check('a missing folder says so', "couldn't be opened" in (r['toast'] or ''), r['toast'])
opened(T + '\\Box\\b.txt'); r = do('wait 300'); check('a file opens its folder', r['place'].endswith('Box') and r['selected'] == ['b.txt'], (r['place'], r['selected']))

opened(T); took = show_in_folder(T, ['b.txt']); r = do('wait 400')
check('"show in folder" selects the file', r['place'] == T and r['selected'] == ['b.txt'], (r['place'], r['selected']))
check('without making the other program wait', took < 3, took)
opened(T + '\\Box'); took = show_in_folder(T + '\\Box', ['a.txt', 'c.txt']); r = do('wait 400')
check('also with several files', r['place'].endswith('Box') and r['selected'] == ['a.txt', 'c.txt'] and took < 3, (r['place'], r['selected'], took))
check('and the folder was not opened twice', len(r['tabs']) == n, r['tabs'])

# The switch in Customize. Test builds keep it in a registry place of their own.
PLACE = r'Software\RustExplorerTest'
def command():
    try:
        return winreg.QueryValue(winreg.HKEY_CURRENT_USER, PLACE + r'\Classes\Directory\shell\open\command')
    except FileNotFoundError:
        return None
check('off at first', not r['opens_folders'] and command() is None, command())
q = subprocess.run([EXE, '--folders', 'on'], timeout=20); check('can be switched on', q.returncode == 0 and command() == f'"{EXE}" "%1"', command())
q = subprocess.run([EXE, '--folders', 'off'], timeout=20); check('and off without leftovers', q.returncode == 0 and command() is None, command())
r = do('key ctrl+Comma', 'wait 400', 'move 960 500', *['wheel -5', 'wait 20'] * 14, 'wait 400', 'click 795 590', 'wait 300')
check('the switch in Customize turns it on', r['opens_folders'] and command() == f'"{EXE}" "%1"', (r['toast'], command()))
r = do('click 795 590', 'wait 300')
check('and off again', not r['opens_folders'] and command() is None and 'File Explorer' in r['toast'], (r['toast'], command()))
opened(T); code = stop(); check('closes cleanly', code == 0, code)
check('nothing stays behind in the list of folder windows', signed_up() == known, (known, signed_up()))
check('no crash log', not os.path.exists(S + '/data/crash.txt'))
for k in (PLACE + r'\Classes', PLACE):
    winreg.DeleteKey(winreg.HKEY_CURRENT_USER, k)  # Refuses unless it is empty.
finish()
