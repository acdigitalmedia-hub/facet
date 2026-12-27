"""The end of a run: two stings that play once, and the calm loops behind the results."""
from kit import *


def victory():
    a = prog("F C/E Dm Bb Gm F/A Bb C"); b = prog("Bb F/A Gm C Bb F/A Eb C")
    T = "D5:2 A5:1.5 G5:.5 | F#5:1 E5:3 | D5:1.5 E5:.5 F#5:1 B5:1 | A5:1.5 G5:.5 D5:2 | G5:1.5 F#5:.5 E5:1 G5:1 | F#5:1.5 E5:.5 D5:1 A4:1 | B4:1.5 D5:.5 G5:1 F#5:1 | E5:4"
    M = "D5:1.5 C5:.5 Bb4:1 F5:1 | C5:3 A4:1 | Bb4:1.5 A4:.5 G4:1 D5:1 | C5:2 E5:2 | F5:2 D5:1 Bb4:1 | A4:1 C5:1 F5:2 | G5:2 Bb5:1 G5:1 | G5:2 E5:2"
    all_ = a + b + a
    return Piece("victory", 96, 92, [
        Part("oboe", 0, T, [(0, .55), (12, .68), (32, .5)], gain=1, attack=.07, shift=-9, lead=True), Part("violins", 32, M, [(0, .55), (24, .8), (32, .65)], gain=3, attack=.1, desks=2, swell=.12, lead=True),
        Part("violins", 64, T, [(0, .68), (12, .8), (32, .5)], gain=3, attack=.09, desks=2, shift=3, swell=.1, lead=True), Part("horn", 64, T, [(0, .6), (12, .7), (32, .45)], gain=0, attack=.08, desks=2, shift=-9, lead=True),
        Part("flute", 40, "r:2 Bb5:1 A5:1 | G5:4 | r:4 | r:2 A5:1 C6:1 | Bb5:4 | C6:4", .55, gain=0), Part("horn", 32, "D4:4 | C4:4 | D4:4 | E4:4 | D4:4 | F4:4 | G4:4 | G4:4", [(0, .35), (24, .55), (32, .4)], gain=-1, attack=.14, desks=2),
        Part("harp", 0, fig(all_, "F2", "0:.5 2:.5 3:.5 4:.5 5:.5 4:.5 3:.5 2:.5"), [(0, .45), (64, .52), (96, .42)]),
        *strings(0, a, [(0, .28), (32, .34)], "A3", top=False), *strings(32, b, [(0, .34), (24, .52), (32, .4)], "A3", top=False), *strings(64, a, [(0, .5), (12, .58), (32, .3)], "A3", top=False),
        Part("bass_pizz", 0, fig(all_, "E1", "b:2 b:1 2:1"), .45), Part("trombone", 64, fig(a, "F2", "0+2:4"), [(0, .4), (32, .25)], gain=-2, attack=.12),
        Part("glock", 64, "F6:2 C7:2 | r:4 | F6:3 D6:1 | r:4 | Bb5:2 G5:2 | A5:2 F6:2 | r:4 | G5:4", .4), Part("timpani", 64, "F2:4 | r:4 | D3:4 | Bb2:4 | r:4 | A2:4 | Bb2:4 | C3:2 C3:2", .5),
        Hit(SWELL_SOFT, 64, -9, .3), *[Hit(TRI[k % 2], q, -12, .4) for k, q in enumerate((0, 16, 32, 48, 64, 80))], *drum(SOFT, 64, "x...o...", 8, gain=2),
    ], lufs=-15.5)


def defeat():
    a = prog("Dm Bb F C Gm Dm/F Edim A"); b = prog("Dm Bb Gm Dm Bb Gm Asus4 A")
    return Piece("defeat", 64, [(0, 66), (28, 66), (32, 62), (36, 68), (56, 66), (64, 58)], [
        Part("violin", 0, "D4:2 A4:1.5 G4:.5 | F4:3 D4:1 | A4:1.5 G4:.5 F4:1 C5:1 | G4:4 | Bb4:1.5 A4:.5 G4:2 | A4:2 F4:2 | G4:1 E4:1 Bb4:2 | A4:4", [(0, .5), (12, .62), (24, .7), (32, .45)], gain=3, attack=.11, release=.4, swell=.15, lead=True),
        Part("oboe", 32, "F5:2 E5:1 D5:1 | D5:3 Bb4:1 | G4:1 Bb4:1 D5:1.5 C5:.5 | A4:4 | D5:1.5 C5:.5 Bb4:1 F4:1 | G4:2 Bb4:2 | A4:2 D5:2 | C#5:4", [(0, .55), (12, .65), (32, .4)], gain=2, attack=.08, release=.35, lead=True),
        Part("cellos", 32, "D3:2 A3:1.5 G3:.5 | F3:4 | G3:2 Bb3:2 | A3:4 | F3:2 Bb3:2 | Bb3:2 D4:2 | D4:4 | C#4:2 E4:2", [(0, .5), (20, .65), (32, .3)], gain=2, attack=.14, swell=.12, release=.5),
        *strings(0, a, [(0, .24), (24, .42), (32, .28)], "A3", attack=.4, release=.6, top=False),
        Part("violas", 32, voice(voices(b, "A3", 3), 1), [(0, .3), (20, .42), (32, .2)], attack=.35, release=.6), Part("bass", 32, fig(b, "E1", "b:4"), [(0, .32), (20, .45), (32, .22)], attack=.3, release=.6),
        Part("violins", 32, voice(voices(b, "D4", 3), 2), [(0, .22), (20, .35), (32, .15)], attack=.4, release=.6),
        Part("harp", 0, fig(a + b, "D2", "0:1 2:1 3:1 4:1"), [(0, .36), (64, .32)]), Part("horn", 16, "r:4 | F3:4 | G3:4 | E3:4", .3, attack=.25, desks=2),
    ], lufs=-15.5, hall=1.2, ride=.45)


def victory_sting():
    c = "F5+D5:.5"
    return Piece("victory_sting", 14, 104, [
        Part("trumpet", .25, "A4:.5 A4:.25 A4:.25 D5:1 F5:1 G5:1 A5:4.5", [(0, .8), (4, .95), (5, .85), (8.5, .6)], gain=6, attack=.03, desks=2, release=.5, lead=True),
        Part("horn", 1.25, "A4:1 Bb4:1 C5:1 D5:4.5", .9, gain=2, attack=.04, desks=3, release=.5), Part("trombone", 1.25, "D3+A3+F#4:1 Bb2+F3+D4:1 C3+G3+E4:1 D3+A3+F#4:4.5", .85, attack=.04, release=.5),
        Part("tuba", 1.25, "D2:1 Bb1:1 C2:1 D2:4.5", .85, attack=.05, release=.5), Part("violins", 1.25, "D5:1 F5:1 G5:1 A5:4.5", .92, gain=4, attack=.05, desks=2, release=.6), Part("violin", 4.25, "F#6:4.5", .8, gain=-2, attack=.06, desks=2, release=.6),
        Part("violas", 1.25, "F#4:1 F4:1 E4:1 D4:.25 F#4:.25 D4:.25 F#4:.25 D4:.25 F#4:.25 D4:.25 F#4:.25 D4+F#4:2.5", .85, gain=1, attack=.04, release=.5), Part("cellos", 1.25, "D3:1 Bb2:1 C3:1 D3:4.5", .9, gain=1, attack=.05, desks=2, release=.6), Part("bass", 1.25, "D2:1 Bb1:1 C2:1 D2:4.5", .9, attack=.05, release=.6),
        Part("timpani", 1.25, "D3!:1 Bb2:1 C3:1 D3!:1", .9, gain=2), Part("timpani_roll", 4.75, "D3:3.5", [(0, .8), (2, .55), (3.5, .7)], attack=.1, release=.4), Part("glock", 4.25, "D6:.25 F#6:.25 A6:.25 D7:2", .6, gain=2),
        Part("harp", 3.75, "D4:.125 E4:.125 F#4:.125 A4:.125 D5:.125 E5:.125 F#5:.125 A5:.125 D6:2", .7), Hit(CLASH, 4.25, -2, .2), Hit(BIG[0], 1.25, -2, 0), Hit(BIG[1], 4.25, 1, 0),
    ], lufs=-13, loop=False)


def defeat_sting():
    return Piece("defeat_sting", 12.6, 76, [
        Part("horn", .25, "A3:1 D4:1 | F4:1.5 E4:.5 | D4:1.5 Bb3:.5 | A3:4", [(0, .7), (3, .8), (6, .5), (10, .25)], gain=4, attack=.07, desks=2, release=.7, lead=True),
        Part("cellos", .25, "D3:2 Bb2:2 G2:2 D2:4", [(0, .7), (6, .5), (10, .25)], gain=3, attack=.09, desks=2, release=.8), Part("bass", .25, "D2:2 Bb1:2 G1:2 D2:4", [(0, .7), (6, .5), (10, .25)], gain=2, attack=.09, release=.8),
        Part("violas", .25, "F3:2 D3+F3:2 D3+G3:2 D3+F3:4", [(0, .6), (6, .42), (10, .2)], gain=1, attack=.14, release=.8), Part("violins", 2.25, "D5:2 Bb4:2 A4:4", [(0, .5), (4, .4), (8, .15)], gain=1, attack=.16, desks=2, release=.9),
        Part("trombone", .25, "D3+A3:2 Bb2+F3:2 G2+D3:2 D3:3", [(0, .55), (6, .3), (9, .15)], gain=0, attack=.09, release=.7),
        Part("timpani", .25, "D3!:2 Bb2:2 G2:2 D3:4", [(0, .8), (6, .45)], gain=2), Hit(BIG[0], .25, -1, 0), Hit(SOFT[0], 6.25, 2, 0), Part("harp", 6.25, "D3:.5 A3:.5 D4:.5 F4:.5 A4:2", .4),
    ], lufs=-13.5, loop=False, hall=1.2)


PIECES = [victory, defeat, victory_sting, defeat_sting]
