<programme>
    <fonction nom="factorielle" params="n: u64" retour="u64">
        <si test="n <= 1">
            <retour>1</retour>
        </si>
        <retour>n * factorielle(n - 1)</retour>
    </fonction>

    <fonction nom="principal" retour="i32">
        <pour nom="i" de="0" a="11">
            <afficher>i, "! = ", factorielle(i)</afficher>
        </pour>
        <retour>0</retour>
    </fonction>
</programme>
