<programme>
    <!-- Le tableau est emprunté en écriture pour la durée de l’appel. -->
    <fonction nom="trier" params="t: &mut [i32; 5]">
        <pour nom="i" de="1" a="longueur(t)">
            <fixe nom="x" valeur="t[i]" />
            <var nom="j" valeur="i" />
            <tantque test="j > 0 && t[j - 1] > x">
                <modifier cible="t[j]" valeur="t[j - 1]" />
                <modifier cible="j" valeur="j - 1" />
            </tantque>
            <modifier cible="t[j]" valeur="x" />
        </pour>
    </fonction>

    <fonction nom="principal">
        <var nom="valeurs" type="[i32; 5]" valeur="[9, -3, 7, 0, 4]" />
        <appel>trier(&mut valeurs)</appel>
        <pour nom="i" de="0" a="longueur(valeurs)">
            <afficher>valeurs[i]</afficher>
        </pour>
    </fonction>
</programme>
