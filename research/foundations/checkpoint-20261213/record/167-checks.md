# Executable challenge to the displacement construction · 20:19–20:26

Test the entire join, including encoder image, cyclic primitivity, first letter, CRC and input projections. In inquiry with NumPy, src/pulse.py is the program compiler, src/pulsefile.py the lifting argument, src/pulse_check.py the test generator. Use lastbit.py from relay/lastbit and the same verifier as relay/placement. I used

~~~sh
python3 -B src/pulse_check.py --verify ../scratch/place-7hjNVW/readpair --save ../scratch/pulse-demo >results/pulse_check.txt
bzip2 -t ../scratch/pulse-demo/*.bz2
(cd ../scratch/pulse-demo && sha256sum *.bz2) >results/pulse_hash.txt
~~~

The verifier path is a locally compiled binary with a temporary name. It takes one stdin block file, checks serial and three-thread decoding and writes bytes. I first supplied an unrelated experimental binary as the verifier by mistake and stopped the incorrect invocation. Only the fresh run with readpair is reported.

* Every emitted command compiler checks all live lanes for both settings at **each** adjacent swap, independent of the eventual program input. 1,020 single-gate compiler tests including all neighbours through width 31 with wide spacing. 464 evaluation tests with flags. The bit hash also involves some direct greedy parses.
* 38 whole BZh9 test cases. In each, compare the literal substitution to writing the full stream again. Construct output, check its first byte against the source program on the assignment and recompute the entire cyclic BWT, primary, RLE2 and MTF and CRC. Check against Python libbz2 and both project decode paths. Further CLI test on the 16 saved samples. Digests include assigned inputs in the order in the driver.
* With fixed selectors, 145 adjacent switches (708 separate commands), ten lanes, 852,014 ordinary output bytes. With fixed payload, 65 switches, 835,256 bytes. These examples fit because the flag uses dense spacing. Also tested wide spacing with the whole file for a single switch.

The wording at the end of §166 about two final letters refers to alternatives for **one** L position. There is only one entropy symbol at this choice. All asymptotic statements use scaled fields. This experiment supplies no evidence for abundance of the crossing mechanism in the target source. It establishes that first-byte complexity depends in a very specific way on the relation between selecting and moving, even when leading symbols and codebooks individually look simple.
