# HTML_COMEBACK 0.5

HTML_COMEBACK est un langage compilé à balises françaises. On écrit les instructions avec des balises comme `<si>` et les calculs avec des expressions comme `(x >> 4) & 15`. Les fichiers `.html2` peuvent être compilés en bytecode H2B ou en exécutables natifs. Trois bibliothèques intégrées permettent de calculer sur des vecteurs et d’entraîner des modèles sur CPU ou sur GPU NVIDIA, AMD ou Apple Silicon. Le format `<application>` cible aussi le web, le bureau et le mobile.

## Démarrage rapide

Sous Windows x64, télécharge et décompresse [l’archive de la version 0.5](https://github.com/LooperSalty/HTML_COMEBACK/releases/tag/v0.5.0). Le générateur natif x64, le compilateur H2B et sa machine virtuelle sont intégrés à `html_comeback.exe`. Lance ces commandes depuis le dossier décompressé, sans installation de Rust.

```powershell
.\html_comeback.exe new demo.html2
.\html_comeback.exe native demo.html2
.\demo.exe
.\html_comeback.exe test demo.html2 --native
.\html_comeback.exe run exemples/perceptron.html2 --native
.\html_comeback.exe vm demo.html2
.\html_comeback.exe bytecode exemples/xor.html2
.\html_comeback.exe vm exemples/xor.h2b
```

Tu peux copier `demo.exe` seul sur un autre PC Windows x64. Pour reconstruire le compilateur lui-même depuis ses sources ou utiliser le moteur étendu, installe Rust, Cargo et l’éditeur de liens de ta plateforme. Depuis la racine du dépôt, lance les commandes suivantes.

```powershell
cargo build --release --offline
Copy-Item .\target\release\html_comeback.exe .\html_comeback.exe
.\html_comeback.exe run exemples/depart.html2
.\html_comeback.exe test exemples/depart.html2
```

Sous macOS Apple Silicon et Linux, utilise un terminal dans le dossier du dépôt avec une chaîne Rust native.

```sh
cargo build --release --offline
./target/release/html_comeback vm exemples/depart.html2
./target/release/html_comeback web exemples/match.html2
```

Le format est `.html2`. Les fichiers `.bal` de la version 0.1 restent lisibles. Un navigateur ouvre la page produite par `web`.

## Une application pour le web, le bureau et le mobile

[Point par point](exemples/match.html2) est un compteur de match avec prénoms modifiables, annulation de point, annonce du gagnant et mémorisation locale. Les commandes suivantes partent du même fichier. Pour créer ta propre copie, utilise `html_comeback new mon_app.html2 --app`.

```powershell
.\html_comeback.exe check exemples/match.html2
.\html_comeback.exe web exemples/match.html2
.\html_comeback.exe desktop exemples/match.html2
.\html_comeback.exe mobile exemples/match.html2
.\html_comeback.exe android exemples/match.html2
.\html_comeback.exe apk exemples/match.html2
```

| Commande | Fichier ou dossier produit | Prérequis |
|---|---|---|
| `web` | `match.html` contient l’interface, le CSS et le JavaScript. Ouvre-le dans un navigateur. | Compilateur HTML_COMEBACK seul |
| `desktop` | `match.exe` sous Windows ou `match` sous macOS et Linux. Le lanceur intègre la page, l’extrait dans le dossier utilisateur et l’ouvre en fenêtre Edge ou Chrome sous Windows, ou dans le navigateur par défaut. | Génération directe sur Windows x64. Ailleurs, Rust et éditeur de liens. Navigateur à l’exécution |
| `mobile` | `match.pwa/` contient une application web installable. Sers le dossier en HTTPS puis ajoute la page à l’écran d’accueil sur Android ou iOS. Le premier chargement met les fichiers en cache pour le mode hors ligne. | Navigateur compatible PWA. Pour tester localement, utilise `python -m http.server 8000 --bind 127.0.0.1 --directory exemples/match.pwa` et ouvre http://localhost:8000. |
| `android` | `match.android/` est un projet Android Studio avec WebView locale, accessible hors ligne, sans permission Internet. | Android Studio pour ouvrir et modifier le projet |
| `apk` | `match.android/app-debug.apk` pour Android 8 ou plus récent. La clé de développement locale reste dans le dossier généré. Ne partage pas cette clé et utilise une signature de production pour une distribution en magasin. | Python 3.11+, JDK 17 dans le PATH, SDK Android avec `platforms;android-36` et `build-tools;36.0.0`. Configure `ANDROID_HOME` si nécessaire. |

L’option `-o` choisit le fichier ou le dossier de destination. Les exports remplacent les fichiers générés de même nom. Choisis un dossier dédié. L’export iPhone passe par une PWA. Cette version ne produit pas de paquet iOS natif.

### Écrire une interface

```html
<application titre="Compteur" identifiant="compteur" memoire="vrai">
    <etat nom="points" valeur="0" />
    <texte role="score" valeur="points" />
    <ligne>
        <bouton texte="Retirer" actif="points > 0">
            <modifier cible="points" op="-" valeur="1" />
        </bouton>
        <bouton texte="Ajouter">
            <modifier cible="points" op="+" valeur="1" />
        </bouton>
    </ligne>
    <si test="points >= 10">
        <texte valeur='"Objectif atteint !"' />
    </si>
</application>
```

- `identifiant` utilise 1 à 48 caractères parmi les minuscules ASCII, les chiffres et le soulignement. Il identifie l’espace de stockage local et le paquet Android. Choisis un identifiant par application.
- `<etat>` déclare un nombre, un booléen ou du texte. `memoire="vrai"` conserve ces valeurs entre les sessions quand le navigateur autorise le stockage local. Réserve ce stockage aux données non sensibles.
- `<champ nom="points" label="Points" />` relie une saisie à l’état. Le rôle d’un `<texte>` peut être `score`, `titre` ou `note`.
- `<ligne>` place les enfants côte à côte. `<panneau couleur="bleu">` accepte également `orange` ou `blanc`.
- `<si>` contrôle l’affichage ou déclenche des actions dans un bouton. Chaque modification actualise la vue. Les expressions acceptent les états, l’arithmétique, les comparaisons, la logique, `abs` et `racine`.
- Les applications utilisent un sous-ensemble réactif distinct de `<programme>`. Les pointeurs et les fonctions d’entraînement ne s’exécutent pas dans la page web.

## Entraîner un modèle sur GPU

Les deux exemples utilisent les mêmes fonctions sur chaque plateforme. Installe Python 3.11+, NumPy et la distribution PyTorch adaptée. `HTML2_PYTHON` permet de choisir l’interpréteur Python. Par défaut, le moteur appelle `python` sur Windows et `python3` ailleurs. La commande `gpu` effectue une multiplication de matrices et vérifie le gradient sur le périphérique détecté.

| Matériel | Valeur de `HTML2_GPU` | Configuration |
|---|---|---|
| NVIDIA | `cuda` | [PyTorch CUDA](https://pytorch.org/get-started/locally/) et pilote NVIDIA compatible |
| AMD | `rocm` | [PyTorch ROCm pour Radeon et Ryzen](https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/). Vérifie le couple carte et OS dans les matrices AMD, en particulier sous Windows. [PyTorch HIP](https://docs.pytorch.org/docs/stable/notes/hip.html) utilise l’API `torch.cuda` pour les GPU AMD. |
| Mac M1 et générations suivantes | `mps` | [PyTorch Metal](https://developer.apple.com/metal/pytorch/) avec Python arm64 et macOS compatible. Dans un environnement virtuel arm64, installe `python3 -m pip install torch numpy`. Le moteur utilise le GPU, jamais le Neural Engine. |

La valeur par défaut `auto` sélectionne le moteur disponible. Une sélection explicite incompatible échoue. Exemple sur Mac après compilation du projet, en remplaçant `mps` par `rocm` sur une machine AMD sous Linux.

```sh
export HTML2_GPU=mps
./target/release/html_comeback gpu
./target/release/html_comeback vm exemples/xor_gpu.html2
./target/release/html_comeback vm exemples/texte_gpu.html2
```

Sous Windows dans PowerShell, utilise la détection automatique ou choisis `rocm` ou `cuda`.

```powershell
$env:HTML2_GPU = "auto"
.\html_comeback.exe gpu
.\html_comeback.exe vm exemples/xor_gpu.html2
.\html_comeback.exe vm exemples/texte_gpu.html2
```

Les deux entraînements ont été testés sur RTX 4070 SUPER avec PyTorch 2.11.0+cu128. La sélection ROCm et MPS a été testée avec des périphériques simulés. Pour valider le matériel local, lance le diagnostic puis les deux exemples.

Le [réseau XOR](exemples/xor_gpu.html2) apprend à distinguer deux classes. Le [modèle de texte](exemples/texte_gpu.html2) prédit le prochain caractère. Voici un programme complet.

```html
<programme>
    <importer nom="llm" />
    <fonction nom="principal">
        <fixe nom="corpus" valeur='"soleil lune soleil lune soleil lune soleil lune "' />
        <var nom="m" valeur="modele_texte(corpus, 8, 32)" />
        <fixe nom="perte" valeur="entrainer_texte_gpu(&mut m, corpus, 120, 0.025)" />
        <afficher>generer_texte(&m, "sol", 21)</afficher>
    </fonction>
</programme>
```

L’entraînement lance [le moteur PyTorch](src/biblio/gpu.py) embarqué dans le programme. Il transfère les données et les poids en FP32 sur le GPU choisi, calcule les prédictions, la perte et les gradients, puis met à jour les poids avec Adam. Il vérifie le périphérique des tenseurs et affiche le GPU et la perte initiale et finale. En cas d’indisponibilité du moteur demandé, la commande échoue. La préparation des données et la génération après entraînement utilisent le CPU. Les poids restent en mémoire jusqu’à la fin du programme. Sur ces très petits exemples, le démarrage de Python peut prendre plus de temps que le calcul CPU.

### Bibliothèques

Place chaque `<importer nom="…"/>` directement dans `<programme>`. La VM H2B et le moteur étendu proposent les trois bibliothèques. Le moteur direct intègre [calcul écrit en HTML_COMEBACK](src/biblio/calcul.html2).

| Bibliothèque | Fonctions |
|---|---|
| [calcul](exemples/calcul.html2) | `produit(&x, &y)` calcule le produit scalaire. `softmax(&x)` normalise les scores. `argmax(&p)` renvoie l’indice du maximum. |
| [neurones](exemples/xor.html2) | `reseau(entrees, caches, classes)` crée un réseau dense à une couche cachée tanh. `apprendre(&mut r, &x, classe, pas)` fait un pas CPU. `entrainer_gpu(&mut r, &x, &y, tours, pas)` utilise un tableau aplati par lignes et un indice de classe par ligne. `classe` et `probabilites` donnent les prédictions. |
| [llm](exemples/texte.html2) | `modele_texte(corpus, contexte, dimension)` crée le vocabulaire et les poids. `entrainer_texte` emploie le CPU, `entrainer_texte_gpu` le GPU. Les deux renvoient la perte moyenne du dernier entraînement. `generer_texte(&m, amorce, n)` prolonge l’amorce de n caractères. |

Pour entraîner le modèle de texte sur un petit fichier UTF-8, déclare `<fixe nom="corpus" valeur='lire_corpus("mon_texte.txt")' />`, puis utilise `&corpus` dans les appels de création et d’entraînement. Choisis une amorce qui ne contient que des caractères du corpus.

La bibliothèque `llm` implémente un **petit modèle de langage expérimental** avec une tête d’attention causale, des plongements partagés et un biais de position relatif. Elle choisit le caractère le plus probable. L’exemple montre la mémorisation d’un motif sur les données d’entraînement. Cette version ne charge pas de grands modèles préentraînés et ne propose pas d’entraînement distribué.

## Premier programme

Enregistre ce fichier sous `essai.html2` en UTF-8 à côté de `html_comeback.exe`.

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
.\html_comeback.exe run .\essai.html2
.\html_comeback.exe build .\essai.html2 --release
.\essai.exe
```

Pour tester immédiatement un exemple fourni, lance `.\html_comeback.exe run .\exemples\binaire.html2` et entre `42`. Le résultat est `42 = 0b00101010`.

## Le compilateur

Le [compilateur autonome](src/vm/compilation.rs) transforme directement les instructions et les expressions en bytecode H2B. Sa [machine virtuelle à pile](src/vm/execution.rs) gère les appels récursifs, les conditions, les boucles, les tableaux et les bibliothèques. Elle travaille avec des entiers signés de 64 bits, des réels de 64 bits, du texte et des booléens. Les annotations ne sont pas toutes vérifiées et les largeurs d’entier ne sont pas imposées. Les blocs de tests sont ignorés par la VM.

### Compilation native directe

`native` transforme le programme en [instructions machine x64](src/vm/natif/x64.rs) et assemble un [exécutable Windows PE32+](src/vm/natif/pe.rs). Le compilateur résout les appels, les sauts et les imports lui-même. Il ne lance ni `rustc`, ni assembleur, ni éditeur de liens externe. Le programme console produit utilise la bibliothèque système Windows `msvcrt.dll`. Il fonctionne sans VM et sans le fichier source.

```powershell
.\html_comeback.exe native exemples/natif.html2 -o pgcd.exe
84, 30 | .\pgcd.exe
.\html_comeback.exe check exemples/tri.html2 --native
.\html_comeback.exe test exemples/perceptron.html2 --native
```

Le premier exemple lit deux nombres et affiche `PGCD = 6`. Le second vérifie le tri. Le dernier entraîne un perceptron sur CPU en code machine et teste les quatre cas de la fonction logique ET.

- **Choix du moteur.** Sous Windows x64, `build`, `run`, `test` et `check` essaient la génération directe. En cas d’échec, ils indiquent le diagnostic puis essaient le moteur étendu. Ajoute `--native` pour interdire ce second essai ou `--rust` pour choisir le moteur étendu. Sur les autres plateformes, le moteur étendu reste le choix par défaut. La commande `native` permet d’y créer un fichier Windows x64.
- **Fonctions prises en charge.** Conditions, boucles, récursion, tests, booléens, chaînes UTF-8, lecture de nombres, entiers, `f64`, tableaux simples, paramètres de tableau `&` et `&mut`, fonctions mathématiques et bibliothèque `calcul`. Les erreurs de division entière par zéro, d’indice et de débordement arithmétique arrêtent le programme. `longueur` compte les octets du texte.
- **Limites du moteur direct.** Chaque fonction dispose de 4 000 octets de pile pour ses variables, temporaires, tableaux et appels. Chaque valeur occupe huit octets. Les valeurs de `u64` et `usize` sont limitées à 2⁶³ − 1. Les tableaux locaux ont une taille fixe. `softmax` exige une longueur connue à la compilation. `lire` accepte jusqu’à 254 octets par ligne, fin de ligne comprise. Les contrôles d’emprunt sont partiels.
- **Moteur étendu.** `--rust` génère du Rust et invoque `rustc`. Utilise-le pour les structures, les pointeurs, le tas, les emprunts de scalaires, les entiers de 128 bits, `f32`, `neurones` et `llm`. Pour entraîner sur GPU sans installer Rust, utilise `vm` avec Python et PyTorch.

### Commandes

| Commande après `.\html_comeback.exe` | Effet |
|---|---|
| `native essai.html2` | Produit directement `essai.exe` pour Windows x64. |
| `vm essai.html2` | Compile en mémoire puis exécute sans `rustc`. Accepte aussi un fichier `.h2b` déjà compilé. |
| `bytecode essai.html2` | Produit `essai.h2b`, exécutable avec la VM. L’option `-o` permet de choisir le chemin. |
| `new essai.html2` | Crée un exemple modifiable avec un test. Refuse d’écraser un fichier existant. |
| `test essai.html2` | Exécute les blocs `<test>` indépendamment de `principal`. |
| `run essai.html2` | Compile dans un dossier temporaire, exécute et transmet le code de sortie. |
| `check essai.html2` | Vérifie la syntaxe et les types sans créer d’exécutable. |
| `build essai.html2 -o test.exe` | Crée un binaire au chemin indiqué. Le mot `build` est facultatif. |
| `rust essai.html2 -o test.rs` | Écrit le code intermédiaire avant la vérification des types. Sans `-o`, l’affiche. |
| `asm essai.html2 --release` | Produit l’assembleur optimisé dans `essai.s`. |
| `--help` | Affiche l’aide. |

`--release` active les optimisations du moteur étendu. Le moteur direct génère le même code avec ou sans cette option. Les commandes `rust` et `asm` utilisent le moteur étendu.

Dans VS Code, ouvre le dossier du projet, puis un fichier `.html2`. **Ctrl+Maj+B** lance le programme actif. Sous Windows, les tâches utilisent `html_comeback.exe` à la racine du dossier, fourni dans l’archive ou copié après compilation. Ailleurs, elles utilisent Cargo. Les tâches *HTML_COMEBACK* permettent aussi de le vérifier ou de créer un exécutable Windows x64 en mode direct. Utilise **Ctrl+Espace** après `bprog`, `bsi`, `bpour`, `btant`, `bvar`, `bfixe`, `bmod`, `baff` ou `bfonc` pour insérer un modèle. La coloration s’appuie sur le mode XML. Utilise `html_comeback check` pour valider la syntaxe HTML_COMEBACK, qui accepte notamment les opérateurs `<` et `&&` tels quels.

## S’entraîner

Ouvre [le premier exercice](exercices/01_pair.html2), remplace la réponse provisoire dans la fonction, puis lance la commande suivante.

```powershell
.\html_comeback.exe test exercices/01_pair.html2
```

En cas d’échec, lis la ligne et la condition indiquées. Recommence jusqu’à obtenir `ok`. Les quatre exercices sont volontairement incomplets. Ils portent sur la [parité](exercices/01_pair.html2), les [conditions](exercices/02_borner.html2), les [boucles](exercices/03_somme.html2) et la [moyenne](exercices/04_moyenne.html2). Les [corrigés](exercices/corriges) passent les mêmes tests.

Déclare un bloc `<test nom="mon_cas">` à côté de tes fonctions. Place dedans des assertions comme `<verifier test="double(3) == 6" message="Vérifie le calcul." />`. Voir [depart.html2](exemples/depart.html2). Dans le programme principal, `<verifier>` reste actif en mode optimisé.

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

| Instruction | Rôle |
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

Un paramètre `t: &[f64]` accepte des tableaux de longueurs différentes. Utilise `&mut [f64]` pour les modifier. L’attribut `op` de `<modifier cible="x" op="+" valeur="1" />` permet une affectation composée. Les fonctions `abs`, `racine`, `exp`, `ln` et `tanh` travaillent en `f64`. La notation scientifique comme `1e-8` est acceptée.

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

- [natif.html2](exemples/natif.html2) calcule un PGCD récursif à partir de deux entrées clavier.
- [perceptron.html2](exemples/perceptron.html2) entraîne un neurone avec la bibliothèque de calcul vectoriel.
- [regression.html2](exemples/regression.html2) apprend une droite par descente de gradient et vérifie une prédiction sur une autre série.

- [bonjour.html2](exemples/bonjour.html2) montre une condition et son alternative.
- [binaire.html2](exemples/binaire.html2) convertit une saisie décimale en huit bits.
- [factorielle.html2](exemples/factorielle.html2) combine récursion, boucle et retour entier.
- [tri.html2](exemples/tri.html2) trie un tableau sur place avec une référence modifiable.
- [memoire.html2](exemples/memoire.html2) alloue un pixel, modifie ses champs, assemble une couleur RGB et libère la mémoire.

## Développement

Le compilateur est écrit en Rust sans dépendance Cargo externe. Cette version a été testée sous Windows x64 avec Rust 1.95 et MSVC.

```powershell
cargo test --offline
python -m unittest discover -s tests -p test_gpu.py
# Vérification Chromium avec Python Playwright et Chromium installés
cargo build --offline
python tests/interface.py
# Test facultatif des deux entraînements GPU en mode H2B et avec le moteur étendu
cargo test --offline --test autonome gpu_reel -- --ignored --nocapture
cargo build --release --offline
Copy-Item .\target\release\html_comeback.exe .\html_comeback.exe
```

Le lecteur de balises se trouve dans [balises.rs](src/balises.rs), l’analyse des expressions dans [expressions.rs](src/expressions.rs), la génération dans [generation.rs](src/generation.rs) et la ligne de commande dans [main.rs](src/main.rs).

Le générateur Windows suit le [format PE de Microsoft](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format) et la [convention d’appel x64](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention?view=msvc-170) pour les appels système. Les [tests natifs](tests/natif.rs) vérifient notamment la compilation avec un `PATH` vide et l’exécution séparée du binaire.

La version 0.5 compile un fichier utilisateur à la fois. Les imports sont limités aux bibliothèques intégrées. Les diagnostics de syntaxe indiquent la position du problème. Les erreurs remontées par Rust désignent la balise associée et peuvent contenir un détail en anglais avec le préfixe interne `b_`.
