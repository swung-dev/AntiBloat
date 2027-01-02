"""Tests of hBrowser in the real engine, on a desktop nobody sees.

    python tests/browser/run.py                 every set, one after the other
    python tests/browser/run.py hostile limits  only these

It needs Windows, Python 3.10 or newer, and an engine: let the program load one (`HyperDesktop.exe --web`), copy the folder
%LOCALAPPDATA%\\Hyper Desktop\\Browser\\engine\\<version> to target\\run\\engine, or name another place in ENGINE.  PICTURES=<folder> saves pictures (package Pillow). The set start also needs the program (HYPER).

    asks        what goes to the internet by itself        clipboard   commands a page slips into the clipboard
    hostile     a page that means harm                     at_rest     what lies on the disk when it is closed
    protection  Leak Guard, Airlock, photos, burn, Spaces  identity    fingerprint, lookalikes, Hyper Private
    forgetting  forgetting sites, levels, start page       helpers     rules, texts, commands, focus, sync
    saving      tables, texts, books, PDF, tricks          settings    first page, every switch, questions
    limits      memory, tabs, processor                    start       the program itself: --web

rest.py only measures. Nothing here touches the real desktop, clipboard, browser or account, and nothing is sent out."""
import subprocess, sys, os
HERE = os.path.dirname(os.path.abspath(__file__))
SETS = 'hostile protection at_rest identity forgetting helpers saving settings limits clipboard asks start'.split()
if __name__ == '__main__':
    if '-h' in sys.argv or '--help' in sys.argv: sys.exit(print(__doc__))
    run = lambda *a: subprocess.run([sys.executable, *a], cwd=HERE, env={**os.environ, 'PYTHONDONTWRITEBYTECODE': '1'}).returncode
    if run('-c', 'import sys; sys.argv = ["dress"]; import stage; stage.dress(); import shutil; shutil.rmtree(stage.HOME, ignore_errors=True)'): sys.exit(1)
    bad = [n for n in sys.argv[1:] or SETS if run('-u', n + '.py')]
    # Profiles that were still in use when their set ended
    if not bad: run('-c', 'import sys; sys.argv = ["end"]; import os, shutil, stage; shutil.rmtree(os.path.dirname(stage.HOME), ignore_errors=True)')
    print('\nall sets are right' if not bad else '\nnot right: ' + ', '.join(bad)); sys.exit(bool(bad))
