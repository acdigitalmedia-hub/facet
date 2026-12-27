"""The waves, the last wave and the boss: the title's leap in minor keys, driven by short bows,
drums and brass."""
from kit import *

DRIVE = "0!:.5 0:.5 2:.5 0!:.5 0:.5 2:.5 0!:.5 2:.5"      # 3+3+2
INNER = "2!:.5 1:.5 0:.5 2!:.5 1:.5 0:.5 2!:.5 1:.5"
SHIMMER = "1:.5 0:.5 1:.5 2:.5 1:.5 0:.5 1:.5 0:.5"
STAB = "0+2+3!:1.5 0+2+3:1.5 0+2+3:1"
LOWSTAB = "b!:1.5 b:1.5 b:1"


def kit332(at, bars, loud=0.0, big=True):
    """Bass drum and toms on 3+3+2."""
    return drum(BIG if big else MID_DRUM, at, "X.......", bars, gain=-1 + loud) + drum(MID_DRUM, at, "...x....", bars, gain=-2 + loud) + drum(TOM_LOUD, at, "x..xoox.", bars, gain=-4 + loud, pan=.25)


def wave1():
    i = prog("Dm Dm Bb C"); a = prog("Dm Dm Bb C Gm F Bb A"); b = prog("Gm Gm Dm Dm Bb C A A"); r = prog("Gm Gm A A")
    all_ = i + a + a + b + r + a
    T = "D4:2 A4:1.5 G4:.5 | F4:1 D4:3 | D4:1.5 E4:.5 F4:1 Bb4:1 | G4:1.5 F4:.5 E4:2 | G4:1.5 F4:.5 D4:1 Bb4:1 | A4:1.5 G4:.5 F4:2 | D4:1 F4:1 Bb4:1 D5:1 |"
    M = "G3:1.5 A3:.5 Bb3:2 | D4:3 Bb3:1 | A3:1.5 G3:.5 F3:2 | A3:4 | Bb3:1.5 C4:.5 D4:2 | E4:2 G4:2 | C#4:2 E4:2 | A4:4"
    D = [(0, .55), (16, .62), (40, .75), (48, .8), (78, .85), (80, .45), (108, .6), (128, .9), (156, .92), (160, .65)]
    return Piece("wave1", 160, 138, [
        Part("cellos_spic", 0, fig(all_, "F2", DRIVE), D, gain=1.5, desks=2),
        Part("bass_spic", 0, fig(all_, "F1", "b!:1.5 b:1.5 b:1"), D, gain=1),
        Part("violas_spic", 0, fig(all_, "G3", INNER), D, gain=0, desks=2),
        Part("violins_spic", 48, fig(a, "A4", SHIMMER), .65, gain=-2.5, desks=2),
        Part("violins_spic", 112, fig(r + a, "A4", SHIMMER), [(0, .5), (16, .75), (48, .75)], gain=-2, desks=2),
        Part("horn", 16, T + "C#5:3 A4:1", [(0, .75), (24, .82), (32, .85)], gain=4.5, attack=.05, desks=3, lead=True),
        Part("violins", 48, T + "C#5:2 E5:2", [(0, .8), (24, .88), (32, .9)], gain=4.5, attack=.07, desks=2, shift=12, swell=.08, lead=True),
        Part("horn", 48, T + "C#5:4", .78, gain=0, attack=.05, desks=2, lead=True),
        Part("cellos", 80, M, [(0, .6), (16, .7), (32, .85)], gain=5, attack=.09, desks=2, swell=.1, lead=True),
        Part("oboe", 88, "r:2 A4:1 Bb4:1 | A4:4 | r:4 | r:2 E5:1 F5:1 | E5:2 C#5:2 | A4:4", .6, gain=2),
        Part("horn", 112, "D4:2 G4:2 | Bb4:4 | A4:2 C#5:2 | E5:4", [(0, .5), (16, .9)], gain=3, attack=.07, desks=2, lead=True),
        Part("violins", 128, T + "C#5:2 E5:2", [(0, .88), (24, .95), (32, .95)], gain=5, attack=.07, desks=2, shift=12, swell=.08, lead=True),
        Part("trumpet", 128, T + "C#5:4", [(0, .78), (32, .88)], gain=1, attack=.04, desks=2, lead=True),
        Part("horn", 128, "A3:2 D4:2 | F4:2 A4:2 | Bb3:2 D4:2 | C4:2 E4:2 | D4:2 G4:2 | C4:2 F4:2 | F4:2 Bb4:2 | E4:2 A4:2", .8, gain=1, attack=.06, desks=2),
        Part("trombone", 16, fig(a, "G2", "0+2+3:4"), [(0, .45), (32, .65)], gain=-3, attack=.09),
        Part("trombone_stac", 48, fig(a, "G2", STAB), .7), Part("tuba_stac", 48, fig(a, "A1", LOWSTAB), .7),
        Part("trombone_stac", 128, fig(a, "G2", STAB), .82), Part("tuba_stac", 128, fig(a, "A1", LOWSTAB), .8),
        Part("trombone", 112, fig(r, "G2", "0+2+3:4"), [(0, .3), (16, .8)], gain=-2, attack=.12),
        Part("flute", 40, "D5:1 F5:1 Bb5:1 D6:1 | C#6:4", .7), Part("flute", 128, T + "C#5:4", .75, gain=-2, shift=24),
        Part("oboe_stac", 0, "r:7 A4:.5 A4:.5 | F5:.5 D5:.5 r:2 A4:.5 A4:.5", .7),
        Part("timpani", 0, fig(i + a + a, "F2", "b!:3 b:1"), D), Part("timpani", 128, fig(a, "F2", "b!:1.5 b:1.5 b:1"), .9),
        Part("timpani_roll", 44, "A2:4", [(0, .3), (4, .95)], gain=-2, attack=.2, release=.1), Part("timpani_roll", 120, "A2:8", [(0, .15), (8, .95)], gain=-1, attack=.3, release=.1),
        Hit(CLASH, 48, -4, .2), Hit(SWELL_LOUD, 16, -10, .3), Hit(CLASH_SOFT, 64, -7, .2), Hit(CLASH, 128, -3, .2), Hit(CLASH_SOFT, 144, -6, .2),
        *kit332(0, 4, -4), *kit332(16, 16), *drum(SOFT, 80, "x...o...", 8, gain=4), *drum(TOM, 96, "o..o..o.", 4, gain=-6, pan=.25), *kit332(112, 4, -3), *kit332(128, 8, .5),
    ], lufs=-14.5, hall=.75, ride=.25)


def wave2():
    i = prog("Gm Gm Eb D"); a = prog("Gm Eb F D Gm Cm Eb D"); b = prog("Cm Gm D Gm Cm Gm/Bb A D")
    all_ = i + a + a + b + a
    T = "G4:1 Bb4:2/3 C5:1/3 D5:2 | Eb5:1 D5:2/3 C5:1/3 Bb4:2 | C5:1 A4:1 F4:1 A4:1 | A4:2 F#4:2 | D5:1 G5:5/3 F5:1/3 D5:1 | Eb5:2 C5:1 G4:1 | Bb4:1 Eb5:1 G5:1 Eb5:1 | F#5:2 D5:2"
    M = "Eb5:3 D5:1 | D5:2 Bb4:2 | C5:1 A4:1 F#4:1 A4:1 | Bb4:4 | G5:3 Eb5:1 | D5:2 G5:2 | E5:2 C#5:2 | D5:4"
    GALLOP = "0!:2/3 0:1/3 2:2/3 0:1/3 0!:2/3 0:1/3 2:2/3 2:1/3"
    D = [(0, .55), (16, .65), (48, .8), (78, .82), (82, .55), (108, .7), (112, .88), (144, .7)]
    trip = lambda at, bars, g: drum(TOM_LOUD, at, "x.oo.ox.oo.o", bars, step=1 / 3, gain=-6 + g, pan=.25) + drum(BIG, at, "X.....x.....", bars, step=1 / 3, gain=-2 + g)
    return Piece("wave2", 144, 134, [
        Part("cellos_spic", 0, fig(all_, "G2", GALLOP), D, gain=2, desks=2), Part("bass_spic", 0, fig(all_, "F1", "b!:1 b:1 b!:1 b:1"), D, gain=1),
        Part("violas_spic", 0, fig(all_, "G3", "1!:2/3 1:1/3 2:2/3 1:1/3 1!:2/3 1:1/3 2:2/3 1:1/3"), D, desks=2),
        Part("horn", 16, T, [(0, .75), (32, .85)], gain=4, attack=.05, desks=3, lead=True),
        Part("violins", 48, T, [(0, .85), (32, .92)], gain=4, attack=.06, desks=2, lead=True), Part("trumpet", 48, T, .72, gain=0, attack=.04, desks=2, lead=True),
        Part("violins", 80, M, [(0, .6), (12, .7), (32, .88)], gain=4, attack=.1, desks=2, swell=.12, lead=True),
        Part("clarinet", 80, "r:2 G4:2/3 C5:4/3 | r:4 | r:2 A4:2/3 D5:4/3 | r:4 | r:2 G4:2/3 C5:4/3 | r:4 | r:4 | F#4:4", .55, gain=1),
        Part("violins", 112, T, [(0, .92), (32, .95)], gain=4.5, attack=.06, desks=2, lead=True), Part("violin", 112, T, .85, gain=-3, attack=.06, desks=2, shift=12, lead=True),
        Part("trumpet", 112, T, .85, gain=1, attack=.04, desks=2, lead=True),
        Part("horn", 112, "D4:3 G4:1 | G4:4 | F4:3 A4:1 | F#4:4 | D4:3 G4:1 | G4:4 | G4:3 Bb4:1 | A4:4", .8, gain=1, attack=.06, desks=2),
        Part("trombone", 16, fig(a, "F2", "0+2:4"), [(0, .4), (32, .6)], gain=-2, attack=.09),
        Part("trombone_stac", 48, fig(a, "G2", "0+2+3!:1 r:2/3 0+2+3:1/3 0+2+3:1 r:1"), .72), Part("tuba_stac", 48, fig(a, "A1", "b!:1 r:2/3 b:1/3 b:1 r:1"), .72),
        Part("trombone_stac", 112, fig(a, "G2", "0+2+3!:1 r:2/3 0+2+3:1/3 0+2+3:1 0+2+3:1"), .85), Part("tuba_stac", 112, fig(a, "A1", "b!:1 r:2/3 b:1/3 b:1 b:1"), .85),
        *strings(80, b, [(0, .4), (32, .65)], "G3", top=False, attack=.12, bass="F1"),
        Part("flute", 72, "Eb5:1 G5:1 Bb5:1 Eb6:1 | D6:4", .7), Part("flute", 112, T, .75, gain=-1, shift=12),
        Part("timpani", 0, fig(all_, "F2", "b!:5/3 b:1/3 b:2"), D),
        Part("timpani_roll", 108, "D3:4", [(0, .3), (4, .95)], attack=.2, release=.1),
        Part("xylo", 112, fig(a, "G5", "0:2/3 1:1/3 2:1 1:2/3 0:1/3 2:1"), .5, gain=-2),
        Hit(CLASH, 48, -5, .2), Hit(CLASH, 112, -3, .2), Hit(CLASH_SOFT, 128, -6, .2), Hit(SWELL_LOUD, 16, -10, .3),
        *trip(0, 4, -4), *trip(16, 8, -1), *trip(48, 8, 0), *drum(SOFT, 80, "x.....o.....", 7, step=1 / 3, gain=4), *trip(108, 1, 0), *trip(112, 8, 1),
    ], lufs=-14.5, hall=.75, ride=.25)


def wave_late():
    i = prog("Em Em Em B"); a = prog("Em Em C D Em G Am B"); k = prog("Em Em F F Em Em B B"); b = prog("C D Em Em C D B B")
    all_ = i + a + a + k + b + a
    T = "E4:2 B4:1.5 A4:.5 | G4:1 F#4:1 E4:2 | G4:1.5 A4:.5 C5:1 E5:1 | D5:3 A4:1 | B4:1.5 C5:.5 B4:1 G4:1 | D5:2 B4:2 | C5:1 E5:1 A4:1 C5:1 | B4:2 D#5:2"
    M = "E5:1.5 F#5:.5 G5:2 | F#5:2 D5:2 | B5:1.5 A5:.5 G5:1 F#5:1 | E5:4 | E5:1 G5:1 C6:2 | A5:1.5 G5:.5 F#5:2 | F#5:1 D#5:1 B4:2 | D#5:2 F#5:2"
    RUN = "0!:.5 0:.25 0:.25 2:.5 0!:.25 0:.25 0:.5 2:.5 0!:.5 2:.25 2:.25"
    D = [(0, .6), (16, .68), (48, .82), (78, .85), (81, .5), (108, .65), (112, .75), (144, .92), (174, .95), (176, .7)]
    return Piece("wave_late", 176, 152, [
        Part("cellos_spic", 0, fig(all_, "E2", RUN), D, gain=2, desks=2), Part("bass_spic", 0, fig(all_, "E1", "b!:1.5 b:1.5 b:1"), D, gain=1),
        Part("violas_spic", 0, fig(all_, "G3", "1!:.5 0:.5 1:.5 2!:.5 1:.5 0:.5 1!:.5 2:.5"), D, desks=2),
        Part("violins_spic", 48, fig(a, "B4", "0:.5 1:.5 0:.5 2:.5 0:.5 1:.5 0:.5 2:.5"), .65, gain=-2, desks=2), Part("violins_spic", 144, fig(a, "B4", "0:.25 0:.25 1:.5 0:.25 0:.25 2:.5 0:.25 0:.25 1:.5 0:.5 2:.5"), .75, gain=-3, desks=2),
        Part("trombone", 16, T, [(0, .78), (32, .88)], gain=3, attack=.05, desks=2, shift=-12, lead=True), Part("horn", 16, T, [(0, .75), (32, .85)], gain=3, attack=.05, desks=2, lead=True),
        Part("trumpet", 48, T, .82, gain=2, attack=.04, desks=2, lead=True), Part("violins", 48, T, .88, gain=4, attack=.06, desks=2, shift=12, lead=True),
        Part("bassoon", 80, "E3:1 F3:1 E3:2 | r:4 | F3:1 G3:1 A3:2 | r:4 | E3:1 F3:1 E3:2 | B3:3 r:1 | D#3:2 F#3:2 | B3:4", .7, gain=8, lead=True),
        Part("violins_trem", 80, "B4:8 | C5:8 | B4:8 | B4:4 D#5:4", [(0, .2), (16, .35), (24, .4), (32, .8)], gain=-1, attack=.3),
        Part("violins", 112, M, [(0, .78), (20, .92), (32, .85)], gain=5, attack=.07, desks=2, swell=.1, lead=True), Part("horn", 112, "G4:4 | A4:4 | B4:4 | G4:4 | G4:4 | A4:4 | F#4:4 | B4:4", .72, gain=1, attack=.08, desks=2),
        Part("trumpet", 144, T, .9, gain=2, attack=.04, desks=2, lead=True), Part("violins", 144, T, .95, gain=5, attack=.06, desks=2, shift=12, lead=True), Part("horn", 144, T, .85, gain=1, attack=.05, desks=2, lead=True),
        Part("flute", 144, T, .8, gain=-2, shift=12), Part("xylo", 144, T, .5, gain=-3, shift=24),
        *[Part("trombone_stac", x, fig(a, "G2", STAB), y) for x, y in ((48, .72), (144, .88))], *[Part("tuba_stac", x, fig(a, "A1", LOWSTAB), y) for x, y in ((16, .6), (48, .72), (144, .88))],
        Part("trombone", 112, fig(b, "G2", "0+2+3:4"), .62, gain=-1, attack=.08), Part("tuba", 112, fig(b, "B1", "b:4"), .6, attack=.08),
        Part("timpani", 0, fig(all_, "E2", "b!:1.5 b:1.5 b:.5 b:.5"), D),
        Part("timpani_roll", 104, "B2:8", [(0, .15), (8, .95)], attack=.3, release=.1),
        Hit(CLASH, 48, -5, .2), Hit(CLASH, 112, -4, .2), Hit(CLASH, 144, -3, .2), Hit(CLASH_SOFT, 160, -6, .2), Hit(SWELL_LOUD, 16, -10, .3),
        *kit332(0, 4, -3), *kit332(16, 16), *drum(TOM_LOUD, 80, "x..x..x.x..xx.x.", 8, step=.25, gain=-5, pan=.25), *drum(BIG, 80, "X.......", 8, gain=-2), *kit332(112, 8, 0), *kit332(144, 8, 1),
        *drum(SNARE, 48, "..x...x.", 8, gain=-9, pan=-.15), *drum(SNARE_LOUD, 144, "..x...x.", 8, gain=-9, pan=-.15),
    ], lufs=-14.5, hall=.65, ride=.25)


def final_wave():
    i = prog("Dm Dm/C Bb A"); a = prog("Dm Dm Bb C Gm F Bb A"); m = prog("Bb C D Bm G F#m Em A"); j = prog("D A/C# Bm G Em D/F# G A"); b = prog("Gm Gm Dm Dm Bb Bb A A")
    all_ = i + a + m + j + b + a + m
    T = "D4:2 A4:1.5 G4:.5 | F4:1 D4:3 | D4:1.5 E4:.5 F4:1 Bb4:1 | G4:1.5 F4:.5 E4:2 | G4:1.5 F4:.5 D4:1 Bb4:1 | A4:1.5 G4:.5 F4:2 | D4:1 F4:1 Bb4:1 D5:1 | C#5:4"
    M = "F5:2 Bb5:1.5 A5:.5 | G5:2 E5:1 G5:1 | A5:1.5 F#5:.5 D5:1 A5:1 | B5:2 A5:1 F#5:1 | G5:1.5 A5:.5 B5:1 D6:1 | C#6:1.5 B5:.5 A5:2 | G5:1 A5:1 B5:1 G5:1 | A5:4"
    J = "D5:2 A5:1.5 G5:.5 | F#5:1 E5:3 | D5:1.5 E5:.5 F#5:1 B5:1 | A5:1.5 G5:.5 D5:2 | G5:1.5 F#5:.5 E5:1 G5:1 | F#5:1.5 E5:.5 D5:1 A4:1 | B4:1.5 D5:.5 G5:1 F#5:1 | E5:4"
    D = [(0, .55), (16, .75), (48, .75), (80, .88), (110, .88), (114, .55), (140, .75), (144, .9), (206, .95), (208, .7)]
    return Piece("final_wave", 208, 144, [
        Part("cellos_spic", 0, fig(all_, "F2", DRIVE), D, gain=1.5, desks=2), Part("bass_spic", 0, fig(all_, "F1", "b!:1.5 b:1.5 b:1"), D, gain=1),
        Part("violas_spic", 0, fig(all_, "G3", INNER), D, desks=2), Part("violins_spic", 144, fig(a, "A4", SHIMMER), .7, gain=-3, desks=2),
        Part("horn", 0, "D4:4 | D4:2 E4:2 | F4:4 | E4:2 C#4:2", [(0, .5), (16, .85)], gain=3, attack=.07, desks=3, lead=True),
        Part("horn", 16, T, .85, gain=5, attack=.05, desks=3, lead=True), Part("trombone", 16, T, .8, gain=0, attack=.05, shift=-12, desks=2),
        Part("violins", 48, M, [(0, .75), (20, .9), (32, .9)], gain=5, attack=.07, desks=2, swell=.1, lead=True), Part("horn", 48, "D4:4 | E4:4 | F#4:4 | F#4:2 D4:2 | G4:4 | F#4:4 | G4:4 | A4:4", .7, gain=1, attack=.08, desks=2),
        Part("trumpet", 80, J, .88, gain=2, attack=.04, desks=2, lead=True), Part("violins", 80, J, .93, gain=5, attack=.07, desks=2, lead=True), Part("violin", 80, J, .8, gain=-3, attack=.07, desks=2, shift=12, lead=True),
        Part("horn", 80, "D4:2 A4:1.5 G4:.5 | F#4:1 E4:3 | F#4:4 | G4:4 | G4:4 | F#4:4 | G4:2 B4:2 | A4:4", .82, gain=2, attack=.06, desks=3),
        Part("cellos", 112, "G3:1.5 A3:.5 Bb3:2 | D4:3 Bb3:1 | A3:1.5 G3:.5 F3:2 | A3:4 | Bb3:1.5 C4:.5 D4:2 | F4:4 | E4:2 C#4:2 | A4:4", [(0, .65), (32, .9)], gain=5, attack=.08, desks=2, lead=True),
        Part("oboe", 116, "r:2 Bb4:1 A4:1 | r:4 | r:2 F5:1 E5:1 | D5:4 | r:4 | E5:4 | C#5:4", [(0, .55), (28, .75)], gain=2),
        Part("violins", 144, T, .92, gain=5, attack=.06, desks=2, shift=12, lead=True), Part("trumpet", 144, T, .85, gain=1, attack=.04, desks=2, lead=True), Part("horn", 144, T, .85, gain=1, attack=.05, desks=2, lead=True),
        Part("violins", 176, M, [(0, .9), (32, .95)], gain=5.5, attack=.07, desks=2, swell=.08, lead=True), Part("trumpet", 176, M, [(0, .8), (24, .88), (32, .8)], gain=0, attack=.04, desks=2, shift=-12, lead=True),
        Part("horn", 176, "D4:2 F4:2 | E4:2 G4:2 | F#4:2 A4:2 | F#4:2 D4:2 | G4:2 B4:2 | A4:4 | G4:2 B4:2 | A4:4", .82, gain=1, attack=.06, desks=2),
        *[Part("trombone", x, fig(c, "G2", "0+2+3:4"), y, gain=-1, attack=.07) for x, c, y in ((48, m, .6), (80, j, .75), (176, m, .78))],
        Part("trombone_stac", 144, fig(a, "G2", STAB), .85), *[Part("tuba_stac", x, fig(c, "A1", LOWSTAB), y) for x, c, y in ((16, a, .7), (48, m, .68), (144, a, .85))],
        *[Part("tuba", x, fig(c, "A1", "b:4"), .7, attack=.07) for x, c in ((80, j), (176, m))],
        Part("flute", 48, M, .7, gain=-1), Part("flute", 80, J, .75, gain=-1, shift=12), Part("flute", 176, M, .8, gain=0),
        Part("glock", 80, "D6:2 A6:2 | r:4 | D6:3 B6:1 | r:4 | G6:2 E6:2 | F#6:2 D6:2 | r:4 | E6:4", .5),
        Part("timpani", 0, fig(all_[:28], "F2", "b!:1.5 b:1.5 b:1"), D), Part("timpani", 144, fig(a + m, "F2", "b!:1.5 b:1.5 b:.5 b:.5"), .9),
        *[Part("timpani_roll", x, "A2:4", [(0, .3), (4, .95)], attack=.2, release=.1) for x in (12, 76, 204)], Part("timpani_roll", 136, "A2:8", [(0, .2), (8, .95)], attack=.3, release=.1),
        *[Hit(CLASH, x, -4, .2) for x in (16, 80, 144, 176)], *[Hit(CLASH_SOFT, x, -6, .2) for x in (48, 96, 160, 192)], Hit(SWELL_LOUD, 76, -8, .3),
        *kit332(0, 4, -3), *kit332(16, 24, 0), *drum(SOFT, 112, "x..o....", 6, gain=4), *kit332(136, 2, -2), *kit332(144, 16, .5), *drum(SNARE_LOUD, 144, "..x...xx", 16, gain=-10, pan=-.15),
    ], lufs=-14.5, hall=.8, ride=.25)


def boss():
    r = prog("Cm:8 Cm:8"); a = prog("Cm Db Cm G Ab Fm Db G"); k = prog("Cm Cm Db Db Cm Cm Ddim G")
    RIFF = "C3!:.5 C3:.5 r:.5 Db3!:.5 C3:1 G2:1 | C3!:.5 C3:.5 r:.5 Eb3!:.5 Db3:1 C3:1 |"
    T = "C4:2 G4:1.5 F4:.5 | Ab4:3 F4:1 | Eb4:1.5 F4:.5 G4:1 C5:1 | B4:3 G4:1 | C5:1.5 Bb4:.5 Ab4:1 Eb4:1 | Ab4:2 F4:2 | F4:1 Ab4:1 Db5:2 | D5:2 B4:2"
    riff = lambda n: (RIFF * n).rstrip("|")
    heavy = lambda at, bars, g: drum(BIG, at, "XX.x....", bars, gain=g) + drum(TOM_LOUD, at, "x..xx.x.", bars, gain=-5 + g, pan=.25)
    D = [(0, .7), (16, .75), (48, .85)]
    low = lambda at, n, d: [Part("cellos_spic", at, riff(n), d, gain=3, desks=2), Part("bass_spic", at, riff(n), d, gain=3, shift=-12), Part("trombone_stac", at, riff(n), d, gain=2, desks=2), Part("tuba_stac", at, riff(n), d, gain=2, shift=0), Part("bassoon_stac", at, riff(n), d, gain=0)]
    return Piece("boss", 176, 118, [
        *low(0, 6, D), *low(144, 4, .95),
        Part("cellos_spic", 48, fig(a, "C2", "0!:.5 0:.5 0:.5 2!:.5 0:.5 0:.5 2!:.5 0:.5"), .85, gain=2, desks=2), Part("bass_spic", 48, fig(a, "E1", LOWSTAB), .85, gain=2), Part("violas_spic", 48, fig(a, "G3", INNER), .8, desks=2),
        Part("cellos_spic", 112, fig(a, "C2", "0!:.5 0:.5 0:.5 2!:.5 0:.5 0:.5 2!:.5 0:.5"), .95, gain=2, desks=2), Part("bass_spic", 112, fig(a, "E1", LOWSTAB), .95, gain=2), Part("violas_spic", 112, fig(a, "G3", INNER), .9, desks=2),
        Part("violins_trem", 16, "G5:8 | Ab5:8 | G5:8 | F#5:4 G5:4", [(0, .2), (32, .75)], gain=0, attack=.3), Part("violas_trem", 16, "C5:8 | Db5:8 | C5:8 | C5:4 B4:4", [(0, .2), (32, .75)], gain=0, attack=.3),
        Part("horn", 16, "r:4 | C4:2 G4:2 | r:4 | Db4:2 Ab4:2 | r:4 | C4:2 G4:2 | F#4:4 | G4:4", [(0, .7), (32, .9)], gain=4, attack=.05, desks=3, lead=True),
        Part("trumpet", 48, T, .82, gain=2, attack=.04, desks=2, lead=True), Part("horn", 48, T, .85, gain=4, attack=.05, desks=3, lead=True),
        Part("trombone_stac", 48, fig(a, "G2", STAB), .8), Part("tuba_stac", 48, fig(a, "A1", LOWSTAB), .85),
        # The eye of the storm.
        Part("clarinet", 80, "C4:2 G4:1.5 F4:.5 | Eb4:4 | Db4:2 Ab4:1.5 G4:.5 | F4:4 | r:4 | r:4 | r:4 | r:4", .6, gain=3, attack=.08, lead=True),
        Part("oboe", 96, "C5:2 G5:1.5 F5:.5 | Eb5:4 | D5:2 F5:2 | G5:4", [(0, .55), (16, .85)], gain=4, attack=.07, lead=True),
        Part("cellos_trem", 80, fig(k, "C2", "b:4"), [(0, .3), (20, .4), (32, .9)], gain=1, attack=.3), Part("bass", 80, fig(k, "E1", "b:4"), [(0, .4), (32, .8)], gain=1, attack=.2),
        Part("violins_trem", 80, "G5:8 | Ab5:8 | G5:8 | Ab5:4 B5:4", [(0, .12), (20, .3), (32, .85)], gain=-1, attack=.4), Part("harp", 80, fig(k[:6], "C2", "0:1 2:1 3:1 2:1"), .55),
        Part("horn", 104, "D4:2 F4:2 | G4:2 B4:2", [(0, .4), (8, .95)], gain=3, attack=.08, desks=2),
        Part("violins", 112, T, .95, gain=5, attack=.06, desks=2, shift=12, lead=True), Part("trumpet", 112, T, .92, gain=2, attack=.04, desks=2, lead=True), Part("horn", 112, T, .9, gain=3, attack=.05, desks=3, lead=True), Part("flute", 112, T, .85, gain=-1, shift=24),
        Part("trombone", 112, fig(a, "G2", "0+2+3!:1.5 0+2+3:1.5 0+2+3:1"), .88, gain=0, attack=.04, release=.12), Part("tuba_stac", 112, fig(a, "A1", LOWSTAB), .95),
        Part("trumpet_stac", 144, "r:3 C5:.5 C5:.5 | Eb5!:1 Db5:1 C5!:1 r:1 | r:3 C5:.5 C5:.5 | F#5!:1 F5:1 Eb5!:1 r:1 | r:3 C5:.5 C5:.5 | Eb5!:1 Db5:1 C5!:1 r:1 | r:2 C5:.5 D5:.5 Eb5:.5 F5:.5 | G5!:1 r:3", .95, gain=6, desks=2, lead=True),
        Part("violins", 144, "G5:4 | Ab5:4 | G5:4 | A5:4 | G5:4 | Ab5:4 | F#5:4 | G5:4", .85, gain=2, attack=.08, desks=2), Part("violas_spic", 144, fig(prog("Cm Cm Cm Cm Cm Cm Cm Cm"), "G3", INNER), .9, desks=2),
        Part("timpani", 0, "C3!:.5 C3:1.5 C3:1 G2:1 | C3!:.5 C3:1.5 C3:1 r:1 | " * 5 + "C3!:.5 C3:1.5 C3:1 G2:1 | G2:1 G2:1 G2:1 G2:1", D, gain=2), Part("timpani", 48, fig(a, "F2", "b!:1.5 b:1.5 b:1"), .85, gain=1),
        Part("timpani", 112, fig(a, "F2", "b!:1.5 b:1.5 b:.5 b:.5"), .95, gain=1), Part("timpani", 144, ("C3!:.5 C3:1.5 C3:1 G2:1 | C3!:.5 C3:1.5 C3:1 r:1 | " * 4).rstrip("| "), .95, gain=2),
        Part("timpani_roll", 104, "G2:8", [(0, .15), (8, .95)], attack=.3, release=.1),
        *[Hit(CLASH, x, -3, .2) for x in (48, 112, 144)], *[Hit(CLASH_SOFT, x, -5, .2) for x in (0, 64, 128, 160)], Hit(SWELL_LOUD, 44, -6, .3),
        *heavy(0, 4, -2), *heavy(16, 8, -1), *kit332(48, 8, 0), *drum(BIG, 80, "x.......", 6, gain=-3), *kit332(112, 8, 1), *heavy(144, 8, .5),
        *drum(SNARE_LOUD, 112, "..x...xx", 8, gain=-10, pan=-.15),
    ], lufs=-14.5, hall=.85, ride=.25)


PIECES = [wave1, wave2, wave_late, final_wave, boss]
