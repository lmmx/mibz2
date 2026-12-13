"""Compile the matched flat-queue loops and count their original machine instructions."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
repo = here.parents[3]
base = repo / 'docs/journal/2026-12-08-routing-and-spelling'
sys.path.insert(0,str(here.parent / 'lazy-returns'))
from count_resolver import instrument

with tempfile.TemporaryDirectory() as folder:
    scratch = Path(folder)
    subprocess.run([sys.executable,base/'allsup_symmetry/reread/prepare.py',scratch],check=True)
    cxx = os.getenv('CXX','g++')
    asm,exe = scratch/'wire.s',scratch/'wire'
    subprocess.run([cxx,'-O3','-march=x86-64-v3','-std=c++17','-mno-red-zone',
                    '-I',scratch,'-I',base/'bwt_surface_and_output_cuts/grammar','-S',
                    here/'wire.cpp','-o',asm],check=True)
    instrument(asm,'# count_plain_wire','plain_ir')
    instrument(asm,'# count_fused_wire','fused_ir')
    instrument(asm,'# count_place_forward','forward_ir')
    instrument(asm,'# count_place_reverse','reverse_ir')
    subprocess.run([cxx,asm,'-o',exe],check=True)
    subprocess.run([exe,*sys.argv[1:]],check=True)
