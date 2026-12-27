<programme>
    <fonction nom="principal">
        <afficher>"Entre un nombre de 0 à 255"</afficher>
        <fixe nom="octet" type="u8" valeur="lire(u8)" />
        <var nom="bits" type="[u8; 8]" valeur="[0; 8]" />
        <pour nom="i" de="0" a="8">
            <modifier cible="bits[i]" valeur="(octet >> (7 - i)) & 1" />
        </pour>
        <afficher>
            octet, " = 0b", bits[0], bits[1], bits[2], bits[3],
            bits[4], bits[5], bits[6], bits[7]
        </afficher>
    </fonction>
</programme>
