"""Starts Rust Explorer (built with `--features drive`) and plays clicks and keys inside its window.

Everything happens in a work folder inside the temp folder, one per test, so tests can run side by side.
"""
import json, os, shutil, subprocess, sys, tempfile, time

NAME = os.path.splitext(os.path.basename(sys.argv[0]))[0]
S = os.path.join(os.path.realpath(tempfile.gettempdir()), 'rx-app-' + NAME).replace('\\', '/')
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
F, R, ERR = S + '/drive.txt', S + '/report.json', S + '/stderr.txt'
running = None

shutil.rmtree(S, ignore_errors=True)
os.makedirs(S)


def program():
    """The program to test: RUST_EXPLORER_EXE, or the debug build."""
    exe = os.environ.get('RUST_EXPLORER_EXE')
    if not exe:
        meta = subprocess.check_output(['cargo', 'metadata', '--no-deps', '--format-version', '1'], cwd=ROOT)
        exe = os.path.join(json.loads(meta)['target_directory'], 'debug', 'rust-explorer.exe')
    if not os.path.exists(exe):
        sys.exit('Build it first: cargo build --features drive')
    return exe


EXE = program()


def start(args=(), data='data', settings=None):
    """Starts the app with its own settings folder."""
    global running
    os.makedirs(f'{S}/{data}', exist_ok=True)
    if settings is not None:
        with open(f'{S}/{data}/settings.json', 'w') as f:
            json.dump(settings, f)
    open(F, 'w').close()
    env = dict(os.environ, RUST_EXPLORER_DATA=f'{S}/{data}', RUST_EXPLORER_DRIVE=F, RUST_BACKTRACE='1')
    running = subprocess.Popen([EXE, *args], env=env, stderr=open(ERR, 'w'), stdout=subprocess.DEVNULL)
    return running


def send(lines, secs=20):
    """Plays steps and returns what the app reports afterwards."""
    if os.path.exists(R):
        os.remove(R)
    with open(F, 'a', encoding='utf8', newline='\n') as f:
        f.write('\n'.join(lines) + '\nreport ' + R + '\n')
    end = time.time() + secs
    while not os.path.exists(R):
        time.sleep(.03)
        if time.time() > end or running.poll() is not None:
            running.kill()
            sys.exit('The app stopped answering. Was it built with --features drive?\n' + open(ERR).read()[-1500:])
    time.sleep(.05)
    with open(R, encoding='utf8') as f:
        return json.load(f)


def do(*lines, wait=250):
    return send([*lines, f'wait {wait}'])


def stop():
    """Closes the app the normal way and returns its exit code."""
    with open(F, 'a') as f:
        f.write('quit\n')
    return running.wait(15)


def until(f, secs=6):
    end = time.time() + secs
    while time.time() < end:
        v = f()
        if v:
            return v
        time.sleep(.05)
    return False


passed, failed = 0, 0


def check(name, good, info=''):
    global passed, failed
    if good:
        passed += 1
        print('  ok  ', name)
    else:
        failed += 1
        print('FAIL  ', name, '|', str(info)[:600])


def finish():
    print(passed, 'passed,', failed, 'failed')
    errors = open(ERR).read()
    if errors:
        print('Printed by the app:', errors[-600:])
    shutil.rmtree(S, ignore_errors=True)
    sys.exit(1 if failed else 0)


sys.stdout.reconfigure(encoding='utf8')
