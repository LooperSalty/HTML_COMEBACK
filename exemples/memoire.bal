<programme>
    <structure nom="Pixel">
        <champ nom="rouge" type="u8" />
        <champ nom="vert" type="u8" />
        <champ nom="bleu" type="u8" />
    </structure>

    <fonction nom="principal">
        <fixe nom="p" type="*Pixel" valeur="allouer(Pixel { rouge: 255, vert: 96, bleu: 0 })" />
        <afficher>"Taille du pixel = ", taille(Pixel), " octets"</afficher>

        <!-- p désigne un Pixel alloué et reste valide jusqu’à liberer(p). -->
        <dangereux>
            <modifier cible="(*p).bleu" valeur="32" />
            <fixe nom="rgb" type="u32"
                valeur="(vers(u32, (*p).rouge) << 16) | (vers(u32, (*p).vert) << 8) | vers(u32, (*p).bleu)" />
            <afficher>"RGB = ", rgb</afficher>
            <appel>liberer(p)</appel>
        </dangereux>
    </fonction>
</programme>
