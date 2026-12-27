"""The editor and the seven kinds of map: music to think by. Each quotes the title's leap (up a
fifth, then down by step) in its own key and colour."""
from kit import *


def editor():
    a = prog("C Am F G C Am Dm G"); b = prog("F C/E Dm C F C/E D G"); o = prog("C F C G")
    T = "C5:1 G5:1.5 F5:.5 E5:1 | C5:1 E5:1 A4:2 | A4:1 C5:.5 D5:.5 F5:1 C5:1 | D5:3 r:1 | E5:1 G5:1.5 F5:.5 E5:1 | C5:1.5 D5:.5 E5:2 | F5:1 E5:.5 D5:.5 A4:1 D5:1 | B4:3 r:1"
    M = "A5:1.5 G5:.5 F5:1 C5:1 | G5:2 E5:2 | F5:1.5 E5:.5 D5:1 A4:1 | E5:3 r:1 | A5:1 F5:1 C6:2 | G5:1 E5:1 C5:2 | D5:1 F#5:1 A5:2 | G5:3 r:1"
    pluck = "r:.5 1+2:.5 r:.5 1+2:.5 r:.5 1+2:.5 r:.5 2+3:.5"
    whole = a + b + a + o
    return Piece("editor", 112, 106, [
        Part("clarinet", 0, T, .6, gain=-1, attack=.05, lead=True),
        Part("flute", 32, M, .6, gain=1, attack=.05, lead=True),
        Part("oboe", 64, T, .6, gain=1, attack=.05, lead=True),
        Part("violins", 64, T, [(0, .4), (16, .5), (32, .4)], gain=0, attack=.12, shift=-12, desks=2),
        Part("clarinet", 96, "E4:1 G4:1.5 F4:.5 E4:1 | F4:1 A4:1 C5:2 | E4:1 G4:1.5 F4:.5 E4:1 | D4:3 r:1", [(0, .5), (16, .35)], gain=1, lead=True),
        Part("bass_pizz", 0, fig(whole, "E1", "b:2 b:1 2:1"), .55),
        Part("violas_pizz", 0, fig(whole, "E3", pluck), .5, gain=0),
        Part("violins_pizz", 32, fig(b + a, "E4", pluck), .45, gain=-2),
        Part("bassoon_stac", 0, fig(whole, "C2", "0:1 r:1 2:.5 2:.5 r:1"), .5, gain=0),
        Part("marimba", 16, fig(whole[4:], "C4", "0:.5 2:.5 3:.5 2:.5 4:.5 3:.5 2:.5 r:.5"), .4, gain=-2),
        Part("harp", 32, fig(b, "C3", "0:.5 1:.5 2:.5 3:.5 4:.5 3:.5 2:.5 1:.5"), .42),
        Part("glock", 64, "r:3 G5:.5 C6:.5 | r:4 | r:3 A5:.5 C6:.5 | r:4 | r:3 G5:.5 C6:.5 | r:4 | r:3 F5:.5 A5:.5 | r:4", .4),
        *strings(32, b, [(0, .2), (16, .3), (32, .25)], "C4"),
        *strings(64, a + o, [(0, .28), (32, .3), (48, .15)], "C4", top=False),
        *drum(TRI, 32, "....o...", 16, gain=-10, pan=.4),
    ], lufs=-15.5, hall=.8)


def meadow():
    a = prog("G D/F# Em C G/B C Am7 D", 3); a2 = a[:6] + prog("D7 G", 3)
    b = prog("Em Bm C G Am Em F D", 3); o = prog("G C/G G C/G Em C Am7 D", 3)
    T = "G4:1 D5:1.5 C5:.5 | B4:1 A4:2 | G4:1 B4:1 E5:1 | E5:1.5 D5:.5 C5:1 | D5:1.5 C5:.5 B4:1 | E5:1 C5:1 G4:1 |"
    M = "E5:2 F#5:1 | D5:2 B4:1 | C5:1 D5:1 E5:1 | D5:3 | C5:1.5 B4:.5 A4:1 | B4:1 G4:1 E4:1 | A4:1 C5:1 F5:1 | E5:1 D5:2"
    arp = "0:.5 2:.5 3:.5 4:.5 3:.5 2:.5"
    return Piece("build_meadow", 120, [(0, 100), (45, 102), (48, 98), (70, 100), (96, 102), (112, 98), (120, 92)], [
        Part("oboe", 0, T + "A4:1 B4:.5 C5:.5 E5:1 | A4:1 B4:1 A4:1", [(0, .5), (12, .62), (24, .5)], gain=-2, attack=.06, lead=True),
        Part("flute", 24, T + "A4:1 C5:1 F#4:1 | G4:3", [(0, .55), (12, .65), (24, .45)], gain=0, attack=.06, shift=12, lead=True),
        Part("clarinet", 48, M, [(0, .55), (12, .62), (18, .55), (24, .65)], gain=3, attack=.07, lead=True),
        Part("violins", 72, T + "A4:1 C5:1 F#4:1 | G4:3", [(0, .6), (12, .72), (24, .5)], gain=2, attack=.1, shift=12, desks=2, swell=.1, lead=True),
        Part("oboe", 72, "B4:3 | A4:3 | G4:1.5 A4:.5 B4:1 | C5:3 | B4:3 | G4:1 A4:1 C5:1 | C5:3 | B4:3", .45, gain=-1),
        Part("flute", 96, "G5:1 D6:1.5 C6:.5 | C6:1 G5:2 | G5:1 B5:1.5 A5:.5 | G5:3 | r:3 | r:1 E5:1 G5:1 | E5:3 | D5:3", [(0, .5), (24, .3)], gain=1, attack=.07, lead=True),
        Part("horn", 72, "D4:3 | D4:3 | E4:3 | E4:3 | D4:3 | E4:3 | D4:3 | D4:3", .42, gain=-2, attack=.15, desks=2),
        Part("harp", 0, fig(a + a2 + b + a2 + o, "G2", arp, 3), [(0, .42), (72, .48), (96, .45), (120, .36)]),
        *strings(24, a2 + b, [(0, .2), (24, .28), (36, .34), (48, .3)], "B3", top=False),
        Part("violins", 48, voice(voices(b, "D5", 3), 1), [(0, .18), (18, .32), (24, .25)], attack=.35, release=.5),
        *strings(72, a2, [(0, .42), (12, .5), (24, .35)], "B3", top=False),
        *strings(96, o, [(0, .32), (24, .15)], "D4"),
        Part("cellos_pizz", 0, fig(a, "G2", "b:3", 3), .5), Part("bass_pizz", 24, fig(a2 + b + a2, "E1", "b:2 2:1", 3), .5, gain=-1),
        Part("glock", 72, "r:2 D6:1 | r:3 | r:2 G5:1 | r:3 | r:2 B5:1 | r:3 | r:2 D6:1 | r:3", .35),
    ], lufs=-15.5, bar=3)


def autumn():
    a = prog("Em C G D Em Am C B7"); b = prog("G D/F# Em C G/B Am D B7")
    T = "E3:2 B3:1.5 A3:.5 | G3:3 E3:1 | D4:1.5 C4:.5 B3:2 | A3:3 F#3:1 | G3:1.5 A3:.5 B3:1 E4:1 | C4:2 A3:1 C4:1 | E4:1.5 D4:.5 C4:1 G3:1 | B3:2 A3:1 F#3:1"
    M = "D5:1.5 E5:.5 D5:1 B4:1 | A4:3 A4:.5 B4:.5 | B4:1 E5:1 G5:1.5 F#5:.5 | E5:4 | D5:1.5 C5:.5 B4:1 D5:1 | C5:2 E5:2 | D5:1.5 C5:.5 A4:2 | F#5:2 D#5:2"
    arp = "0:.5 1:.5 2:.5 3:.5 4:.5 3:.5 2:.5 1:.5"
    return Piece("build_autumn", 96, [(0, 80), (28, 80), (32, 78), (36, 84), (60, 82), (64, 76), (68, 80), (90, 80), (96, 72)], [
        Part("cellos", 0, T, [(0, .58), (16, .7), (24, .72), (32, .55)], gain=4, attack=.1, desks=2, swell=.12, lead=True),
        Part("clarinet", 16, "r:8 | r:2 C5:1 E5:1 | r:4", .4, gain=0),
        Part("violins", 32, M, [(0, .55), (12, .75), (20, .65), (32, .7)], gain=2, attack=.1, desks=2, swell=.12, lead=True),
        Part("oboe", 64, T, [(0, .55), (16, .68), (32, .45)], gain=3, attack=.07, shift=12, lead=True),
        Part("horn", 32, "r:4 | F#4:4 | G4:4 | E4:2 G4:2 | D4:4 | E4:4 | F#4:4 | F#4:4", [(0, .3), (28, .5), (32, .35)], gain=-2, attack=.16, desks=2),
        Part("harp", 0, fig(a, "E2", "0:1 2:1 3:1 4:1"), .4),
        Part("harp", 32, fig(b + a, "E2", arp), [(0, .48), (32, .42), (64, .38)]),
        Part("violas", 0, voice(voices(a, "G4", 3), 0), .25, attack=.35, release=.5),
        Part("violins", 0, voice(voices(a, "G4", 3), 2), [(0, .15), (32, .3)], gain=-1, attack=.4, release=.5),
        *strings(32, b, [(0, .32), (12, .45), (32, .4)], "G3", top=False),
        *strings(64, a, [(0, .3), (16, .36), (32, .2)], "G3"),
        Part("bass_pizz", 0, fig(a, "E1", "b:3 2:1"), .5),
        Part("bassoon", 64, "r:4 | r:2 G3:1 E3:1 | r:4 | r:2 F#3:1 A3:1 | r:4 | r:2 A3:1 E3:1 | r:4 | D#3:4", .4, gain=0),
        *drum([SWELL_SOFT], 32, "x", 1, gain=-12, pan=.3),
    ], lufs=-15.5)


def ash():
    i = prog("Cm Cm Db Cm"); a = prog("Cm Cm Ab Cm/G Fm Db Cm G"); b = prog("Cm Eb Db Cm Ab Fm Ddim G")
    all_ = i + a + b
    return Piece("build_ash", 80, [(0, 66), (16, 68), (44, 70), (72, 68), (80, 62)], [
        Part("bassoon", 16, "C3:2 G3:1.5 F3:.5 | Eb3:1 D3:1 C3:2 | Eb3:1.5 F3:.5 Ab3:1 C4:1 | G3:4 | Ab3:1.5 G3:.5 F3:2 | F3:1 Ab3:1 Db4:2 | C4:1.5 Bb3:.5 G3:2 | D4:2 B3:2", [(0, .6), (24, .8), (32, .6)], gain=1, attack=.08, lead=True),
        Part("horn", 48, "C4:2 G4:1.5 F4:.5 | G4:3 Eb4:1 | F4:1.5 Eb4:.5 Db4:2 | C4:3 G3:1 | Ab3:1 C4:1 Eb4:2 | F4:1.5 Eb4:.5 C4:2 | D4:1 F4:1 Ab4:2 | G4:4", [(0, .5), (16, .6), (26, .75), (32, .4)], gain=3, attack=.1, desks=2, lead=True),
        Part("violins", 48, "r:16 | Ab4:1 C5:1 Eb5:2 | F5:1.5 Eb5:.5 C5:2 | D5:1 F5:1 Ab5:2 | G5:4", [(16, .35), (26, .6), (32, .25)], gain=0, attack=.16, desks=2, release=.5),
        Part("cellos_trem", 0, fig(all_, "C2", "b:4"), [(0, .3), (12, .42), (20, .3), (48, .4), (72, .55), (80, .3)], gain=1, attack=.4, release=.5),
        Part("bass", 0, fig(all_, "E1", "b:4"), [(0, .4), (48, .5), (72, .65), (80, .4)], gain=2, attack=.25, release=.5),
        Part("violas_trem", 16, voice(voices(a + b, "Eb4", 3), 0), [(0, .2), (24, .32), (32, .25), (56, .5), (64, .25)], gain=-1, attack=.5, release=.5),
        Part("violas", 32, voice(voices(a[4:] + b, "Eb4", 3), 1), [(0, .2), (40, .5), (48, .25)], attack=.4, release=.5),
        Part("harp", 0, fig(all_, "C2", "0:1 r:1 2:1 r:1"), .5, gain=1),
        Part("clarinet", 0, "r:4 | r:1 Eb4:1 D4:2 | r:4 | r:1 Eb4:1 D4:1 C4:1", .35, gain=1, lead=True),
        Part("trombone", 48, fig(b, "C2", "0+2:4"), [(0, .25), (24, .45), (32, .3)], gain=-1, attack=.3, release=.5),
        Part("timpani_roll", 64, "r:8 | r:4 | G2:4", [(8, .1), (14, .45), (16, .1)], gain=0, attack=.6, release=.8),
        *drum(SOFT, 0, "x..o....", 20, gain=2), *drum([SWELL_SOFT], 28, "x", 1, gain=-10, pan=.3), *drum([SWELL_LOUD], 72, "x", 1, gain=-10, pan=.3),
    ], lufs=-15.5, hall=1.25, ride=.45)


def marsh():
    i = prog("Am D Am D"); a = prog("Am D Am Em C D F E"); b = prog("Dm Am Bb F Dm Am Bb E"); o = prog("Am D Am D")
    all_ = i + a + b + o
    return Piece("build_marsh", 96, 88, [
        Part("clarinet", 16, "A3:2 E4:1.5 D4:.5 | F#4:1 E4:1 D4:2 | C4:1.5 B3:.5 A3:2 | B3:4 | E4:1.5 G4:.5 E4:2 | F#4:2 A4:1 F#4:1 | A4:1.5 G4:.5 F4:2 | B3:2 E4:2", [(0, .55), (20, .7), (32, .5)], gain=4.5, attack=.08, lead=True),
        Part("flute", 48, "D5:1.5 E5:.5 F5:2 | E5:3 C5:1 | D5:1.5 C5:.5 Bb4:1 F5:1 | C5:4 | F5:1.5 E5:.5 D5:2 | C5:1 E5:1 A5:2 | F5:1 D5:1 Bb4:2 | B4:2 G#4:2", [(0, .5), (22, .65), (32, .45)], gain=2, attack=.08, lead=True),
        Part("bassoon", 48, "r:2 D4:1.5 E4:.5 | C4:2 A3:2 | r:2 D4:1.5 C4:.5 | A3:4 | r:2 F3:1 A3:1 | E4:2 C4:2 | D4:2 Bb3:2 | E3:4", .45, gain=1, attack=.07),
        Part("oboe", 80, "r:2 E5:1.5 D5:.5 | F#5:1 E5:1 D5:2 | r:2 C5:1.5 B4:.5 | A4:4", [(0, .5), (16, .3)], gain=1, lead=True),
        Part("marimba", 0, fig(all_, "A2", "0!:.5 2:.5 4:.5 3!:.5 2:.5 4:.5 1!:.5 2:.5"), [(0, .4), (16, .5), (80, .5), (96, .38)], gain=1),
        Part("cellos_pizz", 0, fig(all_, "C2", "b!:1.5 2:1.5 b:1"), .5, gain=1),
        Part("bass_pizz", 0, fig(all_, "E1", "b:3 b:1"), .5),
        Part("violas_pizz", 32, fig(all_[8:], "D4", "r:1 1+2:.5 r:1.5 0+1:.5 r:.5"), .42),
        Part("harp", 0, "A5:.25 E5:.25 C5:.25 A4:.25 r:3 | r:4 | r:2 B5:.25 F#5:.25 E5:.25 A4:.25 r:1 | r:4", .4),
        Part("harp", 48, fig(b, "D3", "0:.5 1:.5 2:.5 3:.5 4:.5 3:.5 2:.5 1:.5"), .42),
        *strings(48, b, [(0, .25), (24, .38), (32, .3)], "A3", top=False),
        Part("violins_trem", 0, voice(voices(i + a, "C5", 3), 1), [(0, .1), (32, .24), (48, .15)], gain=-3, attack=.6, release=.6),
        Part("violins_trem", 80, voice(voices(o, "C5", 3), 1), [(0, .2), (16, .1)], gain=-3, attack=.6, release=.6),
        *drum(TOM, 16, "o..o..o.", 18, gain=-9, pan=.25), *drum(SOFT, 0, "o.......", 24, gain=0),
    ], lufs=-15.5)


def snow():
    i = prog("Dmaj7 A Dmaj7 A", 3); a = prog("A C#m D A F#m C#m D E", 3); b = prog("F C/E Dm A F G A A", 3); o = prog("Dmaj7 A Dmaj7 A Dmaj7 A E E", 3)
    T = "E5:2 C#5:1 | G#4:1 C#5:1 E5:1 | F#5:2 E5:1 | C#5:3 | A5:2 F#5:1 | G#5:1 E5:1 C#5:1 | D5:1 E5:1 F#5:1 | E5:3"
    all_ = i + a + b + a + o
    return Piece("build_snow", 108, [(0, 86), (12, 88), (58, 90), (60, 82), (64, 90), (84, 90), (100, 86), (108, 80)], [
        Part("violin", 12, T, [(0, .5), (14, .65), (24, .5)], gain=3, attack=.1, release=.35, swell=.12, lead=True),
        Part("glock", 12, "E5:2 C#5:1 | r:3 | F#5:2 E5:1 | r:3 | A5:2 F#5:1 | r:3 | r:3 | E5:3", .42, gain=-1, shift=12),
        Part("flute", 36, "C5:1 F5:1 A5:1 | G5:2 E5:1 | F5:1 E5:1 D5:1 | C#5:3 | A5:1.5 G5:.5 F5:1 | B5:1 A5:1 G5:1 | A5:3 | E5:3", [(0, .5), (15, .7), (24, .45)], gain=2, attack=.07, lead=True),
        Part("violins", 60, T, [(0, .62), (14, .78), (24, .55)], gain=2, attack=.11, desks=2, swell=.12, lead=True),
        Part("violin", 60, T, [(0, .45), (14, .6), (24, .4)], gain=-5, attack=.12, shift=12),
        Part("clarinet", 84, "r:1 F#4:1 A4:1 | C#5:2 A4:1 | r:1 F#4:1 A4:1 | E5:3 | r:3 | r:3 | B4:3 | G#4:3", [(0, .5), (24, .3)], gain=2, lead=True),
        Part("horn", 60, "C#4:3 | E4:3 | F#4:3 | E4:3 | F#4:3 | E4:3 | F#4:3 | G#4:3", [(0, .38), (14, .5), (24, .35)], gain=-2, attack=.16, desks=2),
        Part("harp", 0, fig(all_, "A2", "0:.5 2:.5 3:.5 4:.5 5:.5 4:.5", 3), [(0, .38), (60, .5), (84, .42), (108, .34)], gain=1),
        Part("violins_trem", 0, voice(voices(i + a, "C#6", 3), 1), [(0, .08), (12, .2), (36, .1)], gain=-4, attack=.7, release=.7),
        Part("violins_trem", 84, voice(voices(o, "C#6", 3), 1), [(0, .16), (24, .08)], gain=-4, attack=.7, release=.7),
        *strings(12, a, [(0, .18), (15, .3), (24, .22)], "C#4", top=False),
        *strings(36, b, [(0, .25), (15, .42), (24, .32)], "C4"),
        *strings(60, a, [(0, .42), (15, .55), (24, .4)], "C#4", top=False),
        *strings(84, o, [(0, .28), (24, .14)], "C#4", top=False),
        *[Hit(TRI[k % 2], b, -13, .4) for k, b in enumerate((0, 6, 12, 24, 36, 48, 60, 72, 84, 90, 96))],
        *drum([SWELL_SOFT], 60, "x", 1, gain=-12, pan=.3),
    ], lufs=-15.5, hall=1.15, bar=3)


def desert():
    i = prog("D Eb D Cm"); a = prog("D Eb D Cm D Gm Eb D"); b = prog("Gm Cm F Bb Gm Eb A7 D"); o = prog("D Eb D D")
    all_ = i + a + b + a + o
    T = "D4:2 A4:1.5 G4:.5 | G4:1 F#4:.5 G4:.5 Eb4:2 | D4:1 F#4:1 A4:1.5 Bb4:.5 | G4:1 Eb4:1 C4:2 | A4:2 D5:1.5 C5:.5 | Bb4:1 A4:.5 Bb4:.5 G4:2 | Bb4:1 A4:.5 G4:.5 F#4:.5 G4:.5 Eb4:1 | D4:4"
    M = "D5:1.5 C5:.5 Bb4:1 G4:1 | Eb5:3 D5:.5 C5:.5 | C5:1.5 Bb4:.5 A4:1 F4:1 | D5:4 | G5:1.5 F5:.5 D5:1 Bb4:1 | Bb4:1 Eb5:1 G5:2 | E5:1 C#5:1 A4:1 G4:1 | F#4:3 r:1"
    walk = "b!:1 2:.5 2:.5 b:1 2:1"
    return Piece("build_desert", 128, [(0, 90), (44, 92), (48, 94), (78, 90), (80, 92), (112, 90), (128, 84)], [
        Part("oboe", 16, T, [(0, .55), (16, .7), (32, .5)], gain=-1.5, attack=.05, lead=True),
        Part("violins", 48, M, [(0, .55), (16, .75), (32, .5)], gain=2, attack=.09, desks=2, swell=.12, lead=True),
        Part("clarinet", 48, "Bb3:2 D4:2 | G4:2 Eb4:2 | A3:2 C4:2 | F4:2 D4:2 | Bb3:2 D4:2 | G4:4 | E4:2 G4:2 | A4:3 r:1", .42, gain=0, attack=.08),
        Part("flute", 80, T, [(0, .55), (18, .72), (32, .45)], gain=1, attack=.05, shift=12, lead=True),
        Part("bassoon", 80, T, [(0, .5), (18, .62), (32, .4)], gain=0, attack=.07, shift=-12),
        Part("oboe", 112, "r:2 A4:1.5 G4:.5 | G4:1 F#4:.5 G4:.5 Eb4:2 | D4:4 | r:4", [(0, .45), (12, .3)], gain=1, attack=.06, lead=True),
        Part("clarinet", 0, "r:4 | r:2 G4:1 Eb4:1 | r:4 | r:1 G4:1 Eb4:1 C4:1", .4, gain=1, lead=True),
        Part("cellos_pizz", 0, fig(all_, "C2", walk), [(0, .42), (16, .5), (80, .58), (112, .4)], gain=1),
        Part("bass_pizz", 0, fig(all_, "E1", "b:3 b:1"), .52),
        Part("violas_pizz", 16, fig(a + b + a, "D4", "r:1 1+2:.5 r:1 1+2:.5 r:.5 1+2:.5"), .42),
        Part("harp", 48, fig(b, "G2", "0:.5 1:.5 2:.5 3:.5 4:.5 3:.5 2:.5 1:.5"), .42),
        Part("harp", 0, "D3+A3:4 | r:4 | D3+A3:4 | r:4", .42), Part("harp", 112, "D3+A3:4 | r:4 | D3+A3:4 | D3:4", .38),
        Part("violas", 0, "A3:8 | A3:4 | G3:4", [(0, .15), (16, .28)], attack=.6, release=.6),
        *strings(48, b, [(0, .28), (20, .42), (32, .28)], "A3", top=False),
        *strings(80, a, [(0, .26), (18, .38), (32, .22)], "A3"),
        Part("horn", 80, "D4:4 | Eb4:4 | F#4:4 | Eb4:4 | F#4:4 | G4:4 | G4:4 | F#4:4", [(0, .3), (18, .42), (32, .25)], gain=-3, attack=.18, desks=2),
        *drum(TOM, 8, "x.oox.o.", 26, gain=-8, pan=.25), *drum(SOFT, 0, "x...o...", 32, gain=0),
        *[Hit(TRI[k % 2], b, -14, .4) for k, b in enumerate((14, 30, 46, 62, 78, 94, 110))],
        *drum([SWELL_SOFT], 78, "x", 1, gain=-13, pan=.3),
    ], lufs=-15.5)


def cavern():
    i = prog("F#m D F#m D"); a = prog("F#m A D Bm F#m A E C#m"); b = prog("D A/C# Bm F#m G D/F# E E"); o = prog("F#m D F#m D")
    all_ = i + a + b + a + o
    T = "F#3:2 C#4:1.5 B3:.5 | A3:3 E3:1 | F#3:1 A3:1 D4:2 | B3:3 C#4:.5 B3:.5 | A3:1.5 B3:.5 C#4:1 F#4:1 | E4:2 C#4:1 A3:1 | B3:1 G#3:1 E3:2 | G#3:4"
    M = "F#5:1 A5:1.5 G5:.5 F#5:1 | E5:3 C#5:1 | D5:1 F#5:1.5 E5:.5 D5:1 | C#5:4 | B4:1 D5:1 G5:1.5 F#5:.5 | A5:2 F#5:2 | G#5:1.5 F#5:.5 E5:1 B4:1 | E5:4"
    drops = "r:1.5 C#6:.5 r:1 F#5:1 | r:3 A5:1 | r:2.5 E6:.5 r:1 | r:1 F#5:1 r:2"
    return Piece("build_cavern", 128, [(0, 74), (16, 76), (44, 74), (48, 78), (76, 74), (80, 76), (112, 74), (128, 68)], [
        Part("cellos", 16, T, [(0, .55), (17, .7), (32, .5)], gain=3, attack=.12, desks=2, swell=.12, lead=True),
        Part("flute", 48, M, [(0, .5), (20, .68), (32, .45)], gain=2, attack=.08, lead=True),
        Part("violin", 80, T, [(0, .55), (17, .7), (32, .45)], gain=3, attack=.11, shift=12, release=.4, swell=.12, lead=True),
        Part("clarinet", 80, "r:4 | r:2 C#4:1 E4:1 | F#4:4 | r:2 D4:1 F#4:1 | r:4 | r:2 E4:1 A4:1 | G#4:4 | E4:4", .4, gain=0, attack=.09),
        Part("horn", 48, "D4:4 | C#4:4 | D4:4 | C#4:4 | D4:4 | F#4:4 | E4:4 | G#4:4", [(0, .28), (22, .42), (32, .25)], gain=-2, attack=.2, desks=2),
        Part("harp", 0, fig(all_, "F#2", "0:.5 2:.5 3:.5 4:.5 5:.5 4:.5 3:.5 2:.5"), [(0, .34), (48, .46), (80, .42), (112, .32)], gain=1),
        Part("glock", 0, drops, .36), Part("glock", 112, drops, .32),
        Part("glock", 48, "r:3 A5:1 | r:4 | r:3 F#5:1 | r:4 | r:3 D6:1 | r:4 | r:3 B5:1 | r:4", .34),
        Part("marimba", 80, fig(a, "F#3", "r:1 2:.5 3:.5 r:1 4:.5 2:.5"), .34, gain=-1),
        Part("violins_trem", 0, voice(voices(i + a, "F#5", 3), 1), [(0, .1), (16, .22), (48, .12)], gain=-3, attack=.7, release=.7),
        Part("violins_trem", 80, voice(voices(a + o, "F#5", 3), 1), [(0, .12), (32, .2), (48, .1)], gain=-4, attack=.7, release=.7),
        Part("bass", 0, fig(all_, "E1", "b:4"), [(0, .25), (48, .38), (80, .32), (128, .2)], gain=1, attack=.35, release=.5),
        Part("violas", 0, voice(voices(i + a, "C#4", 3), 1), [(0, .18), (48, .26)], attack=.5, release=.6),
        *strings(48, b, [(0, .28), (22, .42), (32, .28)], "A3", top=False),
        Part("violas", 80, voice(voices(a + o, "C#4", 3), 1), [(0, .3), (48, .15)], attack=.4, release=.6),
        Part("cellos", 80, voice(voices(a + o, "C#3", 3), 0), [(0, .3), (48, .15)], attack=.4, release=.6),
        *[Hit(TRI[k % 2], b, -15, .4) for k, b in enumerate((8, 24, 40, 64, 72, 88, 104, 120))],
        *drum([SWELL_SOFT], 46, "x", 1, gain=-14, pan=.3), *drum(SOFT, 0, "o.......", 32, gain=-3),
    ], lufs=-15.5, hall=1.45)


PIECES = [editor, meadow, autumn, ash, marsh, snow, desert, cavern]
