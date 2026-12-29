#!/usr/bin/env python3
"""Klik, der ikke kan lykkes, må ikke koste en evne: python3 c64/test/klik.py [--vis]

En blokering lige op ad en anden afvises af kernen (som paa pc'en), selv om
figuren under sigtekornet er en gaaende. Panelets antal skal bagefter vaere det
samme som foer klikket; og et klik, der lykkes, koster netop en.
"""
import sys

from spil import Fejl, Spil, level_facts

BLOCKER = 0x33


def main():
    with Spil(bane=1) as g:
        g.boot()
        g.seconds, _ = level_facts(0)
        g.begun, g.table = g.seconds, None
        g.start()
        slot = list(g.head()[12:20]).index(BLOCKER)
        count = lambda: g.head()[20 + slot]
        state = lambda i: g.lemmings()[i]["state"]
        g.run_to(110)
        before = count()
        if g.give(0, BLOCKER, 0) is None:
            raise Fejl("lemming 0 kunne ikke klikkes")
        g.run_to(g.passes() + 2)
        if state(0) != BLOCKER or count() != before - 1:
            raise Fejl(f"den første blokering: tilstand {state(0):#x}, antal {count()} (før {before})")
        x, y = g.lemmings()[0]["x"], g.lemmings()[0]["y"]
        for _ in range(200):
            g.run_to(g.passes() + 1)
            near = [i for i, l in enumerate(g.lemmings()) if i and l["state"] == 0 and not l["gone"] and abs(l["x"] - x) < 7 and abs(l["y"] - y) < 6]
            if near and g.aim(near[0], BLOCKER, g.lemmings()):
                break
        else:
            raise Fejl("ingen kom tæt på blokeringen")
        clicks = g.byte("gives")
        g.give(near[0], BLOCKER, 0)
        if g.byte("gives") == clicks:   # ellers ville et klik ved siden af ogsaa bestaa
            raise Fejl("spillet tog ikke klikket som en tildeling")
        g.run_to(g.passes() + 2)
        now, left = state(near[0]), count()
        print(f"blokering ved siden af en blokering: lemming {near[0]} har tilstand {now:#x}, panelet {left} (før {before - 1})")
        if left != before - 1 - (now == BLOCKER):
            print("FEJL: klikket kostede en evne uden virkning")
            return 1
        print("OK: klikket kostede ikke noget")
        return 0


if __name__ == "__main__":
    sys.exit(main())
