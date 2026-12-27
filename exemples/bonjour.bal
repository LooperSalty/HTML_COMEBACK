<programme>
    <fonction nom="principal">
        <fixe nom="age" type="u8" valeur="20" />
        <si test="age >= 18">
            <afficher>"Majeur à ", age, " ans."</afficher>
        </si>
        <sinon>
            <afficher>"Mineur."</afficher>
        </sinon>
    </fonction>
</programme>
