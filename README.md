# Balise 0.1

Balise est un langage compilé à balises françaises. Un fichier `.bal` décrit un programme natif. On écrit les instructions avec des balises comme `<si>` et les calculs avec des expressions comme `(x >> 4) & 15`.

## Premier programme

Enregistre ce fichier sous `essai.bal` en UTF-8 à côté de `balisec.exe`.

```html
<programme>
    <fonction nom="principal">
        <afficher>"Quel âge as-tu ?"</afficher>
        <fixe nom="age" type="u8" valeur="lire(u8)" />
        <si test="age >= 18">
            <afficher>"Majeur à ", age, " ans."</afficher>
        </si>
        <sinon>
            <afficher>"Encore ", 18 - age, " an(s) avant la majorité."</afficher>
        </sinon>
    </fonction>
</programme>
```

Dans PowerShell, depuis le dossier du projet, lance le programme avec la première commande. Les deux suivantes créent et lancent un exécutable que tu peux conserver.

```powershell
.\balisec.exe run .\essai.bal
.\balisec.exe build .\essai.bal --release
.\essai.exe
```

Pour tester immédiatement un exemple fourni, lance `.\balisec.exe run .\exemples\binaire.bal` et entre `42`. Le résultat est `42 = 0b00101010`.

## Le compilateur

`balisec` analyse les balises, les types et les expressions, puis émet du Rust. Il invoque `rustc` pour vérifier les types et les emprunts, optimiser le code et produire le binaire natif. La compilation nécessite Rust et un éditeur de liens fonctionnel. Le programme compilé s’exécute sans Balise ni Rust installés.

| Commande après `.\balisec.exe` | Effet |
|---|---|
| `run essai.bal` | Compile dans un dossier temporaire, exécute et transmet le code de sortie. |
| `check essai.bal` | Vérifie la syntaxe et les types sans créer d’exécutable. |
| `build essai.bal -o test.exe` | Crée un binaire au chemin indiqué. Le mot `build` est facultatif. |
| `rust essai.bal -o test.rs` | Écrit le code intermédiaire avant la vérification des types. Sans `-o`, l’affiche. |
| `asm essai.bal --release` | Produit l’assembleur optimisé dans `essai.s`. |
| `--help` | Affiche l’aide. |

`--release` active les optimisations pour `build`, `run` et `asm`. La vérification des débordements arithmétiques reste active dans les deux modes.

Dans VS Code, ouvre le dossier du projet, puis un fichier `.bal`. **Ctrl+Maj+B** lance le programme actif avec Cargo. Les tâches *Balise* permettent aussi de le vérifier ou de produire un exécutable optimisé. Utilise **Ctrl+Espace** après `bprog`, `bsi`, `bpour`, `btant`, `bvar`, `bfixe`, `bmod`, `baff` ou `bfonc` pour insérer un modèle. La coloration s’appuie sur le mode XML. Utilise `balisec check` pour valider la syntaxe Balise, qui accepte notamment les opérateurs `<` et `&&` tels quels.

## Syntaxe

Le fichier contient un seul `<programme>` avec des fonctions et des structures. Le point d’entrée est la fonction `principal`, sans paramètre. Elle peut renvoyer un `i32` comme code de sortie. Les noms sont sensibles à la casse. Les commentaires `<!-- comme ceci -->` se placent entre les balises.

### Variables et calculs

```html
<fixe nom="message" type="texte" valeur='"Total = "' />
<var nom="total" type="i32" valeur="0" />
<pour nom="i" de="1" a="5">
    <modifier cible="total" valeur="total + i" />
</pour>
<afficher>message, total</afficher>
```

Ce bloc affiche `Total = 10`. Le type d’une variable peut être déduit de sa valeur initiale. Les guillemets doubles délimitent les chaînes dans les expressions. Pour placer une chaîne dans un attribut, entoure l’attribut d’apostrophes comme dans `valeur='"Total = "'`.

| Balise | Rôle |
|---|---|
| `<fixe … />` et `<var … />` | Déclarent une variable immuable ou modifiable. |
| `<modifier cible="t[i]" valeur="42" />` | Affecte une variable, un élément, un champ ou une valeur déréférencée. |
| `<si test="…">`, `<sinonsi test="…">`, `<sinon>` | Choisissent une branche. Ferme chaque bloc avant d’ouvrir le suivant. |
| `<tantque test="…">` | Répète le bloc tant que le test est vrai. |
| `<pour nom="i" de="0" a="n">` | Parcourt les entiers de 0 inclus à n exclu. |
| `<continuer />` et `<arreter />` | Passent au tour suivant ou quittent la boucle interne. |
| `<afficher>"x = ", x</afficher>` | Affiche les arguments à la suite et termine la ligne. |
| `<appel>trier(&mut t)</appel>` | Exécute une expression et ignore son résultat. |
| `<retour>x * 2</retour>` ou `<retour />` | Quitte la fonction avec ou sans valeur. |

### Fonctions et types

```html
<fonction nom="somme" params="a: i32, b: i32" retour="i32">
    <retour>a + b</retour>
</fonction>
```

Tu peux appeler `somme(2, 3)` dans une expression, y compris dans `<afficher>`. Omettre `retour` déclare une fonction sans résultat. La récursion est possible.

- Les entiers signés ou non signés ont 8, 16, 32, 64 ou 128 bits, par exemple `i32` et `u8`. `isize` et `usize` ont la largeur d’une adresse. Les indices sont de type `usize`.
- Les flottants sont `f32` et `f64`. Les booléens `vrai` et `faux` de type `bool` s’affichent comme `true` et `false`. Le type `texte` désigne une chaîne statique UTF-8.
- Un tableau `[u8; 4]` peut être initialisé avec `[1, 2, 3, 4]` ou `[0; 4]`. `longueur(t)` donne le nombre d’éléments d’un tableau ou d’octets d’un texte.
- `lire(i32)` lit un nombre sur une ligne. Toute saisie invalide, hors limites ou absente arrête le programme avec le code 1.
- `vers(u8, x)` convertit explicitement une valeur. Une réduction de largeur peut supprimer des bits. `taille(T)` et `alignement(T)` renvoient des nombres d’octets.
- Les opérateurs binaires vont par priorité croissante de `||`, `&&`, `|`, `^`, `&`, aux égalités `== !=`, comparaisons `< <= > >=`, décalages `<< >>`, puis `+ -` et `* / %`. Les préfixes `!` et `~` inversent un booléen ou les bits d’un entier. Les parenthèses rendent l’ordre explicite.

### Mémoire

Les structures `<structure>` ont une disposition mémoire de type C, avec alignement et éventuels octets de remplissage. Déclare chaque champ avec `<champ nom="x" type="i32" />`. Construis la valeur avec `Point { x: 5 }` et lis un champ avec `point.x`.

Pour passer une valeur par référence, utilise `&x` en lecture ou `&mut x` en écriture. Les types correspondants sont `&i32` et `&mut i32` pour un entier signé de 32 bits. Le compilateur vérifie les conflits d’emprunt.

```html
<var nom="t" type="[u16; 3]" valeur="[9; 3]" />
<fixe nom="p" type="*u16" valeur="adresse(t[0])" />
<dangereux>
    <modifier cible="*decale(p, 1)" valeur="7" />
</dangereux>
<afficher>t[1]</afficher>
```

Ici, `p` pointe sur le premier élément de `t`. `decale(p, 1)` avance d’un élément, soit deux octets. L’exemple affiche `7`. `nul(u16)` crée un pointeur nul.

**Un bloc `<dangereux>` autorise le déréférencement de pointeurs bruts et la libération manuelle.** Vérifie toi-même la validité, l’alignement et les limites de chaque accès. `allouer(x)` déplace une valeur sur le tas. Appelle `liberer(p)` une seule fois sur son pointeur d’origine, après le dernier accès. Ne libère jamais une adresse issue de `adresse`, un pointeur décalé ou un pointeur nul.

## Exemples complets

- [bonjour.bal](exemples/bonjour.bal) montre une condition et son alternative.
- [binaire.bal](exemples/binaire.bal) convertit une saisie décimale en huit bits.
- [factorielle.bal](exemples/factorielle.bal) combine récursion, boucle et retour entier.
- [tri.bal](exemples/tri.bal) trie un tableau sur place avec une référence modifiable.
- [memoire.bal](exemples/memoire.bal) alloue un pixel, modifie ses champs, assemble une couleur RGB et libère la mémoire.

## Développement

Le compilateur est écrit en Rust sans dépendance Cargo externe. Cette version a été testée sous Windows x64 avec Rust 1.95 et MSVC.

```powershell
cargo test --offline
cargo build --release --offline
Copy-Item .\target\release\balisec.exe .\balisec.exe
```

Le lecteur de balises se trouve dans [balises.rs](src/balises.rs), l’analyse des expressions dans [expressions.rs](src/expressions.rs), la génération dans [generation.rs](src/generation.rs) et la ligne de commande dans [main.rs](src/main.rs).

La version 0.1 compile un fichier à la fois. Elle ne gère pas encore les modules, les génériques utilisateur ou les bibliothèques C externes. Les diagnostics de syntaxe indiquent la position du problème. Les erreurs remontées par Rust désignent la balise associée et peuvent contenir un détail en anglais avec le préfixe interne `b_`.
