"""The title theme: D major, broad and hopeful. Everything else in the game quotes its first bars."""
from perform import Part, Hit, Piece

CY = "VSCO 1 Percussion/varMetal/Cymbals/"
BD = "VSCO 1 Percussion/drums/bass/"

# The theme: up a fourth-and-fifth like light catching an edge, then stepping down.
THEME = "D5:2 A5:1.5 G5:.5 | F#5:1 E5:3 | D5:1.5 E5:.5 F#5:1 B5:1 | A5:1.5 G5:.5 D5:2 | G5:1.5 F#5:.5 E5:1 G5:1 | F#5:1.5 E5:.5 D5:1 A4:1 | B4:1.5 D5:.5 G5:1 F#5:1 |"
MIDDLE = "F5:2 Bb5:1.5 A5:.5 | G5:2 E5:1 G5:1 | A5:1.5 F#5:.5 D5:1 A5:1 | B5:2 A5:1 F#5:1 | G5:1.5 A5:.5 B5:1 D6:1 | C#6:1.5 B5:.5 A5:2 | G5:1 A5:1 B5:1 G5:1 | A5:4"


def arp(bars, order=(0, 1, 2, 3, 4, 3, 2, 1)):
    """Harp: each bar's five notes, rippled in eighths."""
    return " ".join(f"{b.split()[i]}:.5" for b in bars for i in order)


A_HARP = ["D3 A3 D4 F#4 A4", "C#3 A3 C#4 E4 A4", "B2 F#3 B3 D4 F#4", "G2 D3 G3 B3 D4", "E3 G3 B3 D4 G4", "F#3 A3 D4 F#4 A4", "G2 D3 G3 B3 D4", "A2 E3 A3 D4 E4"]

i, a, b, c, o = 0, 16, 48, 80, 112      # intro, theme, middle, theme by all, close
score = [
    # Intro: light on stone.
    Part("violins_trem", i, "A5+D6:8 A5+E6:4 A5+D6:4", [(0, .08), (8, .2), (16, .12)], gain=-5, attack=.5, release=.6),
    Part("cellos", i, "D3:8 G3:4 A3:4", [(0, .15), (8, .32), (16, .25)], attack=.4, release=.5),
    Part("bass", i, "D2:8 G2:4 A2:4", [(0, .15), (8, .3), (16, .25)], attack=.35, release=.5),
    Part("harp", i, arp(["D3 A3 D4 E4 A4", "D3 A3 D4 F#4 A4", "G2 D3 A3 B3 D4", "A2 E3 A3 D4 E4"]), .42),
    Part("glock", i, "r:3 A5:.5 D6:.5 | r:3 E6:1 | r:3 D6:.5 B5:.5 | r:4", .35),
    Part("horn", i, "r:4 D4:2 A4:1.5 G4:.5 | F#4:1 E4:3 | r:4", [(0, .2), (6, .4), (12, .2)], attack=.12, desks=2),
    # The theme, for a flute over harp and quiet strings.
    Part("flute", a, THEME + "E5:2 D5:1 E5:1", [(0, .5), (10, .62), (16, .5), (27, .68), (32, .5)], gain=1, attack=.07, lead=True),
    Part("harp", a, arp(A_HARP), .42),
    Part("violins", a, "r:16 | B4:4 A4:4 G4:4 A4:2 G4:1 A4:1", [(16, .15), (28, .32), (32, .3)], attack=.35, release=.4),
    Part("violas", a, "F#4:4 E4:4 D4:4 B3:4 | G4:4 F#4:4 D4:4 D4:3 C#4:1", [(0, .2), (16, .3), (32, .32)], attack=.3, release=.4),
    Part("cellos", a, "A3:4 A3:4 F#3:4 G3:4 | B3:4 A3:4 G3:4 E3:4", [(0, .22), (16, .32), (32, .36)], attack=.28, release=.4),
    Part("bass", a, "D2:4 C#2:4 B1:4 G1:4 | E2:4 F#2:4 G2:4 A2:4", [(0, .22), (16, .3), (32, .36)], attack=.25, release=.4),
    Part("clarinet", a, "r:8 r:2 F#4:1 D4:1 B4:2 D5:2 | B4:2 G4:2 A4:2 F#4:2 D4:2 B4:2 A4:2 G4:2", [(0, .3), (16, .38), (32, .42)], gain=-2, attack=.09),
    Part("glock", a + 16, "r:3.5 G5:.5 r:3.5 A5:.5 r:3 D6:.5 B5:.5 r:4", .3),
    # Middle: borrowed chords, strings take over and climb.
    Part("violins", b, MIDDLE, [(0, .45), (8, .55), (16, .62), (24, .74), (32, .85)], gain=4, attack=.11, desks=2, swell=.12, lead=True),
    Part("violins", b, "D5:4 C5:4 A4:4 F#4:4 | D5:4 C#5:4 B4:4 D5:2 C#5:2", [(0, .32), (16, .45), (32, .7)], gain=-3, attack=.2, release=.35),
    Part("violas", b, "F4:4 E4:4 F#4:4 D4:4 | B4:4 A4:4 G4:4 E4:4", [(0, .35), (16, .5), (32, .72)], attack=.18, release=.35),
    Part("cellos", b, "Bb2:1 F3:1 Bb3:1 D4:1 | C3:1 G3:1 C4:1 E4:1 | D3:1 A3:1 D4:1 F#4:1 | B2:1 F#3:1 B3:1 D4:1 | G2:1 D3:1 G3:1 B3:1 | F#2:1 C#3:1 F#3:1 A3:1 | E3:1 G3:1 B3:1 D4:1 | A3:4", [(0, .42), (16, .52), (32, .75)], attack=.09),
    Part("bass", b, "Bb1:4 C2:4 D2:4 B1:4 | G1:4 F#1:4 E2:4 A1:4", [(0, .4), (16, .5), (32, .75)], attack=.15),
    Part("bass_pizz", b, "Bb1:4 C2:4 D2:4 B1:4 | G1:4 F#1:4 E2:4 A1:4", .5, gain=-3),
    Part("horn", b, "D4:4 E4:4 F#4:4 F#4:2 D4:2 | D4+G4:4 C#4+F#4:4 E4+G4:4 D4+A4:2 E4+A4:2", [(0, .28), (16, .45), (28, .6), (32, .8)], gain=-3, attack=.14, desks=2, release=.3),
    Part("oboe", b, "r:6 C5:1 E5:1 | r:4 | r:2 F#5:1 D5:1 | r:4 | A5:1.5 G5:.5 F#5:2 | r:8", .5),
    Part("harp", b, arp(["Bb2 F3 Bb3 D4 F4", "C3 G3 C4 E4 G4", "D3 A3 D4 F#4 A4", "B2 F#3 B3 D4 F#4", "G2 D3 G3 B3 D4", "F#2 C#3 F#3 A3 C#4", "E3 G3 B3 D4 G4"]) + " A3:.25 B3:.25 C#4:.25 D4:.25 E4:.25 F#4:.25 G4:.25 A4:.25 B4:.25 C#5:.25 D5:.25 E5:.25 F#5:.25 G5:.25 A5:.25 B5:.25", .5),
    Part("trombone", b + 16, "G2+D3+B3:4 F#2+C#3+A3:4 | E3+G3+B3:4 A2+D3+A3:2 A2+E3+A3:2", [(0, .3), (12, .5), (16, .75)], gain=-2, attack=.16, release=.3),
    Part("timpani_roll", b + 28, "A2:4", [(0, .15), (4, .85)], gain=-3, attack=.3, release=.1),
    Hit(CY + "susp/susp_hit_softmall_f.wav", b + 16, -14, .3),
    # The theme by the whole orchestra.
    Part("violins", c, THEME + "E5:1.5 F#5:.5 E5:2", [(0, .88), (16, .8), (24, .88), (32, .6)], gain=3.5, attack=.09, desks=2, swell=.08, lead=True),
    Part("violin", c, THEME + "E5:1.5 F#5:.5 E5:2", [(0, .8), (24, .8), (32, .55)], gain=-4, attack=.09, desks=2, shift=12, lead=True),
    Part("trumpet", c, "D4:2 A4:1.5 G4:.5 | F#4:1 E4:3 | r:4 r:4 | r:4 | F#4:1.5 E4:.5 D4:1 A4:1 | B4:2 D5:2 | C#5:4", [(0, .75), (8, .6), (20, .6), (30, .72), (32, .45)], gain=-1, attack=.05, desks=2),
    Part("horn", c, "D4:2 A4:1.5 G4:.5 | F#4:1 E4:3 | D4:1.5 E4:.5 F#4:1 B4:1 | A4:1.5 G4:.5 D4:2 | B3+G4:4 A3+F#4:4 | G4:2 B4:2 | A4:4", [(0, .85), (16, .72), (28, .85), (32, .5)], gain=1, attack=.07, desks=3),
    Part("trombone", c, "D3+A3+F#4:4 C#3+A3+E4:4 | B2+F#3+D4:4 G2+D3+B3:4 | E3+G3+B3:4 F#3+A3+D4:4 | G2+D3+B3:4 A2+E3+A3:4", [(0, .72), (16, .6), (28, .72), (32, .4)], gain=-1, attack=.08, release=.3),
    Part("tuba", c, "D2:4 C#2:4 B1:4 G1:4 | E2:4 F#2:4 G1:4 A1:4", [(0, .65), (28, .65), (32, .4)], attack=.09, release=.3),
    Part("violas", c, "F#4:.5 A4:.5 D5:.5 A4:.5 F#4:.5 A4:.5 D5:.5 A4:.5 | E4:.5 A4:.5 C#5:.5 A4:.5 E4:.5 A4:.5 C#5:.5 A4:.5 | D4:.5 F#4:.5 B4:.5 F#4:.5 D4:.5 F#4:.5 B4:.5 F#4:.5 | D4:.5 G4:.5 B4:.5 G4:.5 D4:.5 G4:.5 B4:.5 G4:.5 | E4:.5 G4:.5 B4:.5 G4:.5 E4:.5 G4:.5 B4:.5 G4:.5 | F#4:.5 A4:.5 D5:.5 A4:.5 F#4:.5 A4:.5 D5:.5 A4:.5 | D4:.5 G4:.5 B4:.5 G4:.5 D4:.5 G4:.5 B4:.5 G4:.5 | E4:4", [(0, .7), (28, .7), (32, .45)], gain=1, attack=.05, release=.12),
    Part("cellos", c, "D3:2 A3:2 C#3:2 A3:2 | B2:2 F#3:2 G2:2 D3:2 | E3:2 B3:2 F#3:2 A3:2 | G2:2 D3:2 A2:4", [(0, .8), (28, .8), (32, .5)], gain=1, attack=.09, desks=2),
    Part("bass", c, "D2:4 C#2:4 B1:4 G1:4 | E2:4 F#2:4 G1:4 A1:4", [(0, .8), (28, .8), (32, .5)], attack=.1, desks=2),
    Part("flute", c, THEME + "E5:4", .7, gain=-3, shift=12),
    Part("harp", c, arp(A_HARP), .6, gain=1),
    Part("glock", c, "D6:2 A6:2 r:4 | D6:3 B5:1 r:4 | G6:2 E6:2 | F#6:2 D6:2 | r:4 | E6:4", .5),
    Part("timpani", c, "D3:2 r:1 A2:1 | A2:4 | B2:4 | G2:2 r:1 G2:1 | E3:4 | A2:4 | G2:2 G2:1 G2:1 | A2:4", .7, gain=-2),
    Part("timpani_roll", c + 28, "A2:4", [(0, .5), (4, .1)], gain=-5, attack=.1, release=.5),
    Hit(CY + "clash/crash_hit_ff_loose.wav", c, -5, .2),
    Hit(BD + "bdrum_f_1.wav", c, -2, 0), Hit(BD + "bdrum_mp_1.wav", c + 8, -6, 0), Hit(BD + "bdrum_mp_2.wav", c + 16, -5, 0), Hit(BD + "bdrum_mp_1.wav", c + 24, -5, 0),
    Hit(CY + "susp/susp_hit_softmall_mp.wav", c + 16, -12, .3),
    # Close: the sound thins out to the harp, ready to begin again.
    Part("violin", o, "D5:2 A5:1.5 G5:.5 | F#5:1 E5:3 | D5:4 | r:4", [(0, .5), (6, .55), (12, .3)], attack=.1, release=.5, swell=.15, lead=True),
    Part("violins", o, "F#4:4 E4:4 | D4:4 E4:4", [(0, .35), (16, .12)], attack=.3, release=.6),
    Part("violas", o, "D4:4 C#4:4 | B3:4 C#4:4", [(0, .35), (16, .15)], attack=.3, release=.6),
    Part("cellos", o, "A3:4 A3:4 | G3:4 A3:4", [(0, .38), (16, .15)], attack=.28, release=.6),
    Part("bass", o, "D2:4 C#2:4 | G2:4 A2:4", [(0, .38), (16, .15)], attack=.25, release=.6),
    Part("harp", o, arp(["D3 A3 D4 F#4 A4", "C#3 A3 C#4 E4 A4", "G2 D3 G3 B3 D4", "A2 E3 A3 D4 E4"]), [(0, .45), (16, .35)]),
    Part("clarinet", o, "r:4 r:2 A4:1 C#5:1 | B4:2 G4:2 | A4:4", [(0, .35), (16, .15)], gain=-2),
]
piece = Piece("title", 128, [(0, 82), (14, 84), (16, 88), (46, 86), (48, 90), (74, 92), (79, 80), (80, 90), (108, 90), (112, 82), (128, 80)], score, lufs=-14.5)

PIECES = [lambda: piece]
