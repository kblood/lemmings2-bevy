#!/usr/bin/env python3
"""Bygger siderne: python3 site/build.py. Ret teksten her; *.html skrives forfra."""
import pathlib

HERE = pathlib.Path(__file__).parent
PAGES = [("index", "Overblik"), ("pc", "PC-udgaven"), ("c64", "Vejen til C64"),
         ("skaerm", "Skærm og styring"), ("lager", "Lager og fart"), ("lyd", "Musik"), ("grafik", "Menu og grafik"),
         ("laering", "Fejl og lærdomme")]
RETRO = "https://claude.ai/artifact/RFGKXbXvDmm1njrF7aMwXB"


def page(key, title, lead, body):
    nav = "".join(f'<a href="{k}.html"{" aria-current=page" if k == key else ""}>{n}</a>' for k, n in PAGES)
    names = [k for k, _ in PAGES]
    i = names.index(key)
    step = ""
    if i + 1 < len(PAGES):
        step = f'<p class="next"><a href="{PAGES[i + 1][0]}.html">Næste: {PAGES[i + 1][1]} &rarr;</a></p>'
    name = "Lemmings 2 til Bevy og C64" if key == "index" else f"{title} · Lemmings 2"
    (HERE / f"{key}.html").write_text(f"""<!DOCTYPE html>
<html lang="da">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{name}</title>
<meta name="claude:search" content="Udviklingsloggen for en ny motor til Lemmings 2 i Rust og Bevy og dens udgave til Commodore 64. Flere sider på dansk med tidslinje, tabeller og diagrammer. {title}.">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Chakra+Petch:wght@600;700&family=IBM+Plex+Mono:wght@400;500&family=IBM+Plex+Sans:wght@400;500;600&display=swap">
<link rel="stylesheet" href="style.css">
</head>
<body>
<header><a class="brand" href="index.html">Lemmings 2 <span>/ udviklingslog</span></a><nav>{nav}</nav></header>
<main>
<h1>{title}</h1>
<p class="lead">{lead}</p>
{body}
{step}
</main>
<footer>Et hobbyprojekt, ikke tilknyttet rettighedshaverne til Lemmings. Kildekode uden spillets filer:
<a href="https://github.com/kblood/lemmings2-bevy">github.com/kblood/lemmings2-bevy</a>. Skrevet med hjælp fra AI-agenter.</footer>
</body>
</html>
""")


def table(head, rows):
    h = "".join(f"<th>{c}</th>" for c in head)
    r = "".join("<tr>" + "".join(f"<td>{c}</td>" for c in row) + "</tr>" for row in rows)
    return f'<div class="scroll"><table><thead><tr>{h}</tr></thead><tbody>{r}</tbody></table></div>'


def flow(*steps):
    return '<ol class="flow">' + "".join(f"<li><b>{a}</b><span>{b}</span></li>" for a, b in steps) + "</ol>"


def line(*items):
    return '<ol class="time">' + "".join(f"<li><time>{d}</time><h3>{h}</h3><p>{t}</p></li>" for d, h, t in items) + "</ol>"


page("index", "Fra Amiga til Commodore 64",
     "Lemmings 2 genskabt som ny motor i Rust og Bevy, og derefter presset ned i en C64 Ultimate. Her står, hvordan det gik til, også det der gik galt.",
     """
<dl class="facts">
<div><dt>Baner sammenlignet med originalen</dt><dd>124 / 124</dd></div>
<div><dt>Evner i PC-udgaven</dt><dd>51</dd></div>
<div><dt>Lemminger på C64 på én gang</dt><dd>100</dd></div>
<div><dt>Trin i sekundet</dt><dd>12,5</dd></div>
</dl>
<h2>Forløbet</h2>
""" + line(
    ("24. december 2026", "PC-udgaven lægges på GitHub", "Motoren findes allerede. Kun kode kommer med; spillets filer læses fra ens egen kopi."),
    ("26. december", "C64 planlægges og prøves", "Rust bygges til 6502. Reglerne fylder for meget, så den del der kører hvert trin, skrives i hånden."),
    ("26.–27. december", "Kernen passer med originalen", "Gang, fald og otte evner giver samme tilstand som PC-udgaven, trin for trin."),
    ("27. december", "Rigtig maskine", "Samme resultat på en C64 Ultimate. Kursen lægges om: REU, filer på USB og turbo i stedet for en almindelig C64."),
    ("27. december", "Det ligner et spil", "Ny spilskærm med banens billede, panel, sigtekorn, scrolling og 100 lemminger."),
    ("28. december", "Musik og mus", "Amigaens titel- og Classic-melodi omsat til SID og bygget ind. 1351-mus. Én fil på USB sætter maskinen op og starter spillet."),
    ("28. december", "Menu og kort", "Hovedmenu, stammekort, banesider og resultat med medaljer og talisman."),
    ("28. december", "Farverne", "Egen 16-farvers palet på Ultimate, ny omregning af billederne og forsøg med to billed-AI'er."),
) + f"""
<h2>To projekter</h2>
<p>C64-udgaven låner værktøj fra <a href="{RETRO}">bevy-retro</a>, et kit der får små Bevy-spil til at køre på DOS, Amiga og PC og har metoder til C64.
Lydomsætteren og joystick-rutinerne kommer derfra. Bevy-retro har sin egen side.</p>
<h2>Om billeder og lyd</h2>
<p>Siden viser ingen grafik eller musik fra det originale spil. De tilhører andre, og de ligger heller ikke i git.</p>
""")

page("pc", "PC-udgaven", "En ny motor, der spiller Amiga-udgavens baner. Reglerne er oversat fra det originale 68000-program.",
     "<h2>Delene</h2>" + flow(
         ("l2-data", "Læser baner, stilarter, figurer, skrifter, musik og effekter fra spillets filer."),
         ("l2-sim", "Reglerne. Uden Bevy, uden ur og uden tilfældighed udefra: samme input giver samme spil."),
         ("l2-app", "Skærmbilleder, tegning og lydmiks som almindelig Rust, med Bevy udenom.")) + """
<h2>Originalen som facit</h2>
<p>I stedet for at gætte på, om en regel er rigtig, sammenlignes motoren med optagelser fra det originale program. Efter hvert trin sammenlignes hver lemming, terrænet, lydene, uret og tælleren.</p>
""" + table(["Optagelser", "Ens", "Trin"], [
    ["Banerne ved start", "124 af 124", "–"], ["Baner uden input", "124 af 124", "86.800"],
    ["51 evner × 6 terræner × 2 retninger", "612 af 612", "159.120"], ["Tilfældige evner", "109 af 109 og 124 af 124", "43.600 og 110.701"],
    ["Tilfældig mus", "124 af 124", "173.263"], ["Lemminger tabt ned på genstande", "124 af 124", "111.600"]]) + """
<p>Ét trin er ét gennemløb af originalens hovedløkke, 12,5 i sekundet. Billederne sammenlignes på samme måde, punkt for punkt. Testene gemmer kun kontrolsummer, ikke billeder.</p>
<h2>Ikke gjort eller ikke efterprøvet</h2>
<ul><li>Intro, pokalscenen og slutningen.</li><li>Web-udgaven bygger, men er ikke prøvet i en browser.</li>
<li>Mus og taster er testet i koden, ikke med hånden i vinduet.</li><li>Intet er sammenlignet med en rigtig Amiga.</li></ul>
<p class="note">Arbejdet før 24. december er ikke bevaret trin for trin i git, så denne side beskriver resultatet og metoden, ikke historien.</p>
""")

page("c64", "Vejen til C64", "64 KB og en 6502 mod et spil skrevet til 68000. Planen var at dele reglerne som Rust. Den holdt kun delvist.",
     """<h2>Planen</h2>
<p>Forbilledet var et tidligere projekt, hvor regler i ren heltals-Rust bygges både til PC og til 6502. Derfor blev reglerne gjort uafhængige af standardbiblioteket, adresser ændret til 32 bit, og banedata flyttet til REU'en (RAM-udvidelsen).</p>
<h2>Væggen</h2>
<p>Den delte kerne endte med at kunne oversættes til 6502. Men programmet blev for stort. Selv efter en lang række forsøg på at skære fra lå koden på omkring 46–47 KB, før der var plads til grafik og data.</p>
""" + flow(
    ("Rust til 6502", "Virker, men fylder for meget."),
    ("Skæringer", "Tynde varianter, pakning, opdeling. Alle målt, ingen nok."),
    ("Håndskrevet 6502", "Gang, fald og evner skrevet i assembler med Rust-udgaven som facit.")) + """
<h2>Sådan blev den kontrolleret</h2>
<p>PC-udgaven skriver en kontrolsum for tilstanden efter hvert trin. C64-kernen skal give den samme. En fejl viser sig med nummeret på det første trin, der afviger.</p>
""" + table(["Prøve", "Resultat", "Hvor"], [
    ["Gang og fald", "1000 af 1000 trin ens", "VICE og C64 Ultimate"],
    ["Otte evner: klatrer, graver, bygger, vægbryder, minearbejder, faldskærm, sprænger, blokør", "Ens i alle 1000–1001 trin", "VICE"],
    ["Ti faste løsninger på Classic-banerne", "10 af 10, 2400 trin hver", "VICE"],
    ["Spillet spiller selv de ti baner", "10 af 10 vundet", "VICE"]]) + """
<h2>Kursskiftet</h2>
<p>En god udgave til en almindelig C64 virkede usandsynlig. Målet blev derfor en <b>C64 Ultimate</b> med 16 MB REU, ekstra fart og filer på USB eller SD-kort. En kassetteudgave kan komme senere.</p>
""")

page("skaerm", "Skærm og styring", "Den første spilbare skærm viste tegn i stedet for terræn. Dommen var klar: det lignede ikke en port af noget.",
     """<h2>Ny skærm</h2>
<p>PC'en regner banens billede, panelet og lemmingerne om til C64's multicolour-bitmap på forhånd og lægger det i REU'en. C64'en skal kun hente det, kameraet ser.</p>
""" + flow(
    ("Hent", "40 × 20 tegn fra REU'en ind i den skjulte skærm med DMA."),
    ("Tegn", "Lemmingerne tegnes oven i billedet af en blitter i assembler."),
    ("Skift", "De to skærme byttes mellem to billeder, så intet blinker.")) + """
<p>Første forsøg brugte hardwaresprites og kunne kun vise otte lemminger. En stamme er 60. Nu tegnes de i bitmappen, der er plads til 100, og den eneste sprite er sigtekornet.</p>
<h2>REU-kortet</h2>
""" + table(["Adresse", "Indhold"], [
    ["<code>0x30000</code>", "Hoved: mål, farver, evner, antal, scrollgrænser"], ["<code>0x30400</code>", "Panelet"],
    ["<code>0x32000</code>", "Banens bitmap"], ["<code>0x3a000</code>, <code>0x3b000</code>", "Banens skærm- og farveram"],
    ["<code>0x5c000</code>", "Tabel over lemmingbilleder pr. tilstand"], ["<code>0x5c400</code>", "Lemmingbillederne, 64 byte pr. billede"]]) + """
<h2>Styring</h2>
""" + table(["Joystick i port 2", "Tastatur", "Gør"], [
    ["Retning", "Piletaster", "Flytter sigtekornet; mod kanten scroller banen"], ["Fire på en lemming", "RETURN", "Giver den valgte evne"],
    ["Fire på panelet", "1–8 eller QWEASDZX", "Vælger evne"], ["Fire på pause", "Mellemrum", "Pause"], ["Fire to gange på nuke", "", "Giv op"], ["", "R / M", "Forfra / menu"]]) + """
<p>Lemmingerne må bruge de farver, cellen har. I tætte felter kan en lemming derfor få banens farver.</p>
<h2>Mangler</h2>
<p>Klap, udgang og andre figurer står stille. Vifte og nuke-effekt findes ikke. Kun Classic-stammen kan spilles; grundlaget for de andre stammers evner er lagt, men de er ikke flyttet over.</p>
""")

page("lager", "Lager og fart", "120 baner fylder mere, end nogen diskette kan. Og 1 MHz er ikke nok til 100 lemminger.",
     """<h2>Hvor banerne ligger</h2>
<p>Hver bane er et færdigt REU-billede på 512 KB. De ligger efter hinanden i én fil på 60 MB, og ved banestart beder spillet maskinen (Command Interface) om at hente det rigtige stykke direkte ind i REU'en. Ingen udpakning.</p>
""" + table(["Mulighed", "Plads", "Vurdering"], [
    ["Filer på USB/SD, hentet til REU", "Hele kortet", "Valgt og prøvet"], ["Kassettefil", "Op til 4 MB", "Mulig senere; udpakker mangler"],
    ["Diskette D64/D71/D81", "170–800 KB", "For lille og langsom (ca. 400 byte/s)"], ["DNP", "Op til 16 MB", "Ikke emuleret som drev af maskinen"]]) + """
<h2>Ét sted at starte</h2>
<p>Ved siden af <code>lemmings2.prg</code> på USB-stikket ligger <code>lemmings2.cfg</code>. Maskinen sætter selv REU, Command Interface og turbo efter den, når spillet startes.</p>
<h2>Fart</h2>
<p>Med indstillingen "C64U Turbo Registers" skruer spillet selv op under spil og ned til 1 MHz under indlæsning. Takten holdes af et ur i maskinen på 12,5 trin i sekundet.</p>
<p>Med 100 lemminger gik 30 spilsekunder på 30 rigtige sekunder. Uden turbo, for eksempel i VICE, sakker spillet bagud, cirka en fjerdedel med 50 ude.</p>
<p class="note">Først så det ud til, at turbo slet ikke virkede. Indstillingen stod på Off, og måletælleren løb rundt. Rigtigt målt giver maskinen op til 63 gange normal fart.</p>
<h2>Prøv den i VICE</h2>
<pre>sh c64/vice.sh 1      # bane 1-120; RETURN starter</pre>
<p>Banefilerne skal først laves ud fra ens egen kopi af spillet; opskriften står i <code>c64/LAGRING.md</code>.</p>
""")

page("lyd", "Musik", "Amigaen spiller samplede instrumenter på fire kanaler. C64's lydchip har tre stemmer og fire bølgeformer.",
     """<h2>Omsæt noderne, ikke lyden</h2>""" + flow(
    ("Instrumenter", "Grundtonen findes i hvert sample, og den bølgeform der ligner mest vælges."),
    ("Afspil", "Modulet spilles 50 gange i sekundet og giver tonehøjde og styrke pr. kanal."),
    ("Tre af fire", "De kraftigste kanaler får stemmerne og bliver på dem, så længe de er med."),
    ("SID-registre", "Værktøjet fra bevy-retro skriver dem ud.")) + """
<p>Første metode lod værktøjet gætte tonerne ud fra den færdige lyd. Den fik det bedste tal (afstand 3,9 mod 6,6) og lød klart værst. Tallet kunne altså ikke bruges til at vælge. Ørerne afgjorde det.</p>
<h2>Målt</h2>""" + table(["Hvad", "Størrelse eller værdi"], [
    ["Registre", "750 byte i sekundet; 120 s = 88 KB"], ["Samme melodi som ordrer til bevy-retros afspiller", "30 KB"],
    ["Lydstyrkens forløb mod værktøjets prøvelyd: VICE / rigtig maskine", "0,69 / 0,35"]]) + """
<p>Forskellen mellem emulator og maskine er ikke undersøgt. Maskinen har ingen fysiske SID-chips.</p>
<h2>I spillet</h2>
<p>Titel- og Classic-melodien ligger i REU'en og spilles af en afbrydelse 50 gange i sekundet. Før spillede spillet en midlertidig melodi fra hovedløkken, som sakkede bagud, når der var travlt. De andre stammers melodier mangler.</p>
""")

page("grafik", "Menu og grafik", "Menuen og kortet var tegnet til 256 farver. C64 har 16 faste, og i hver lille celle må der kun være få af dem.",
     """<h2>Reglerne</h2>
<p>Menu og kort vises i 160 × 200 brede punkter. Hver celle på 4 × 8 punkter må bruge tre farver ud over én baggrund, der er fælles for hele skærmen. Banesider og resultat vises i 320 × 200 med to farver pr. 8 × 8 celle, så teksten kan læses.</p>
<h2>Forløbet</h2>
""" + table(["Problem", "Løsning"], [
    ["Brune bogstaver og lyserødt logo", "Farven vælges efter kulør fra en håndskrevet tabel i stedet for den nærmeste."],
    ["Lilla dragter på lemmingerne", "Panelets lilla korn vandt cellerne; feltet gøres sort."],
    ["Stenbaggrund, der druknede teksten", "Baggrunden på banesiderne er sort."],
    ["\"Sports\" kunne læses som \"Smorts\"", "Stammenavnene har fået deres egen smalle skrift."],
    ["For få farver", "Egen palet på Ultimate, valgt ud fra billederne; en til menu, en til kort, en til siderne."],
    ["Tynde streger forsvandt", "Ny omregning, se nedenfor."]]) + """
<h2>Omregningen</h2>""" + flow(
    ("Vægt", "Kanter og mørke omrids tæller mere end flader."),
    ("Pris", "Hver af de 16 farver prissættes mod begge de oprindelige punkter bag et bredt punkt."),
    ("Celle", "Alle 455 valg af tre farver prøves."),
    ("Baggrund", "Den fælles farve vælges med samme sum.")) + """
<p>Med egen palet ligger billedet nu tæt på originalen. Med C64's faste farver er der to valg: menuen regnes direkte, så fladerne er rolige, men lilla bliver gråt og rødt lyserødt. Kortet skal bruge farvetabellen, ellers bliver det grønne brunt, og det er derfor stribet.</p>
<h2>To billed-AI'er</h2>
""" + table(["Forsøg", "Udfald"], [
    ["Google Antigravity fik hovedmenuen og reglerne", "Skrev sit eget program med et bedre resultat end vores. Dets generelle regler er bygget ind."],
    ["FLUX.3 retter hele skærmen i ComfyUI", "Gav ikke noget ud over omregningen alene."],
    ["FLUX.3 tegner knapper og logo om", "Lettere at læse med egen palet, men andre bogstavformer. Ikke taget med."]]) + """
<h2>To udgaver</h2>
""" + table(["", "Ultimate", "Uden Ultimate"], [
    ["Farver", "Egen palet", "C64's 16"], ["Baner", "Hentes fra USB", "De ti Classic-baner i REU"],
    ["Fart", "Turbo", "1 MHz, sakker bagud"], ["Status", "Kører", "Kun prøvet i VICE"]]) + """
<p class="note">En C64 uden Ultimate kan ikke selv fylde sin REU. Til rigtig hardware mangler en indlæser fra diskette.</p>
""")

page("laering", "Fejl og lærdomme", "Det meste af tiden gik med ting, der så ud til at virke, eller så ud til at være umulige.",
     "<h2>Fejl der narrede os</h2>" + table(["Symptom", "Årsag"], [
    ["Disken gav aldrig data", "<code>LOAD</code> med A forskellig fra 0 verificerer i stedet for at hente. Ingen fejlmelding."],
    ["Turbo virker ikke", "Indstillingen var slået fra, og tælleren løb rundt."],
    ["Tastatur og joystick død på rigtig maskine", "Portenes retningsregistre blev aldrig sat, og rækker og kolonner var byttet om."],
    ["Mellemrum gav altid evnen til samme lemming", "Koden ledte efter de forkerte tilstande."],
    ["Banen løste sig selv", "Testens løsningsplan kørte også i normalt spil."],
    ["Vinderlyd ved at give op", "Forkert effektnummer."],
    ["Knapperne nederst til højre manglede toppen", "Panelets tekstlinje lå hen over dem."]]) + """
<h2>Arbejdsmåden</h2>
<ul>
<li><b>Ét facit.</b> Kontrolsummer pr. trin gjorde "virker det?" til et ja eller nej.</li>
<li><b>Log for hver runde.</b> Planen noterede, hvad der var prøvet, hvad der virkede, og hvad der ikke var prøvet.</li>
<li><b>Flere agenter.</b> Afgrænsede opgaver, for eksempel en evne ad gangen, blev givet til andre agenter og flettet ind, når pariteten holdt.</li>
<li><b>Grønne tests er ikke et spil.</b> Alle kriterier var krydset af, og skærmen lignede stadig ikke spillet. Det opdagede et menneske.</li>
<li><b>Se billedet, ikke hukommelsen.</b> En hukommelsesudlæsning kan være rigtig, mens skærmen er tom.</li>
</ul>
""")
