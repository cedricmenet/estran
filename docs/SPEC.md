# Spécification : vérificateur de domaines de validité pour Rust

Version du 20 décembre 2026. Exportée depuis le document de travail : en cas d'écart, c'est ce fichier qui est à mettre à jour.

## Objectif et garantie

L’outil prouve qu’un programme Rust ne quitte jamais le domaine de validité de ses opérations : aucun dépassement arithmétique, aucune division par zéro, aucun accès hors bornes dans le code qu’il a analysé.

Le domaine de validité d’une fonction est l’ensemble des valeurs d’entrée pour lesquelles toutes ses opérations sont définies. Pour `fn double(x: i32) -> i32 { x * 2 }`, c’est `i32::MIN / 2 ..= i32::MAX / 2`.

Quatre principes fixent le comportement de l’outil :

- **Régime strict.** L’outil refuse tout ce qu’il ne sait pas prouver, comme le borrow checker. Aucun bug du périmètre ne passe. En contrepartie, il refuse parfois du code correct.
- **Toujours une issue.** Un refus se résout par un `requires` plus étroit, une garde à l’exécution ou une opération vérifiée (`checked_mul`, `saturating_add`).
- **Sans solveur côté utilisateur.** Chaque décision repose sur un algorithme déterministe. Un même code donne toujours le même verdict, dans un délai compatible avec un éditeur.
- **Garantie bornée et explicite.** La promesse est « le code analysé ne sort jamais de son domaine », et non « le programme ne plante jamais ». Le code non analysé est listé dans un rapport.

## Périmètre et non-objectifs

L’outil couvre les erreurs d’exécution liées aux valeurs numériques, et rien d’autre.

**Dans le périmètre**

- Dépassement arithmétique sur les entiers (`+`, `-`, `*`, négation, décalages).
- Division et reste par zéro, et le cas `MIN / -1`.
- Conversions `as` avec perte.
- Accès hors bornes sur tableaux, slices et `Vec`.
- Paniques explicites : `unwrap`, `expect`, `assert!`, `debug_assert!`, `panic!`, `unreachable!`.
- Validation des valeurs aux frontières du programme (réseau, fichiers, arguments).
- Suggestions de réécriture vers une variante équivalente au domaine plus large ou moins coûteuse.

**Hors périmètre**

- La correction fonctionnelle : l’outil ne dit pas ce qu’une fonction calcule, seulement qu’elle reste définie.
- La terminaison, la concurrence, la sûreté mémoire du code `unsafe`.
- Le découpage de `str` et `String`. Il panique aussi hors frontière de caractère UTF-8, ce que les longueurs ne capturent pas : `"é"[0..1]` panique alors que `0 <= 1 <= len`.
- Les flottants dans un premier temps. La précision des calculs flottants est un sujet distinct, traité plus tard par la réécriture.

**Sémantique retenue**

Le principe est de partir de la règle la plus stricte et de n’ouvrir qu’ensuite. Assouplir une règle ne casse aucun code déjà accepté ; la durcir, si.

- **Dépassement.** Toujours refusé, quel que soit le profil de compilation, y compris en release où Rust enroule silencieusement. La soustraction non signée (`a >= b`) et les décalages (`n < bits`) suivent la même règle. Les conditions sont dérivées des opérations elles-mêmes, et non des assertions du MIR, qui dépendent de l’option `overflow-checks`. Les variantes `checked_*`, `wrapping_*` et `saturating_*` sont définies partout et toujours acceptées.
- **Conversions.** `x as T` exige que `x` soit représentable dans `T`, et l’outil ne proteste que s’il ne sait pas le prouver. `(x & 0xFF) as u8` est ainsi accepté sans annotation. La largeur de `usize` est celle de la cible de compilation, indiquée dans le rapport. Entier vers flottant est toujours accepté. Flottant vers entier est accepté, et le résultat reçoit le domaine complet du type cible.
- **Génériques.** Chaque instanciation concrète est analysée comme une fonction ordinaire, avec son propre contrat. Les fermetures sont couvertes par la même règle. Une fonction générique publique jamais instanciée est listée dans le rapport comme non vérifiée.
- **Appels dynamiques.** Pour `dyn Trait` et les pointeurs de fonction, le contrat par défaut est le domaine complet : toute implémentation doit accepter toutes les entrées de son type, et sa valeur de retour a le domaine complet. Un contrat plus précis peut être déclaré sur le trait ; chaque implémentation doit alors l’accepter au minimum.
- **Paniques explicites.** Une panique est une sortie de domaine comme une autre. `x.unwrap()` exige que `x` soit `Some` ou `Ok`, `assert!(c)` exige `c`, `panic!()` exige que le point ne soit jamais atteint. Ces conditions remontent vers les appelants comme celles de l’arithmétique. `debug_assert!` est traité comme `assert!`, indépendamment du profil.
- **Dérogations.** Si une règle s’avère trop contraignante, le repli est une dérogation explicite et locale, sur une fonction ou un module, et jamais un comportement qui dépend du profil. Chaque dérogation apparaît dans le rapport de couverture, comme un bloc `unsafe`.

**Position par rapport à l’existant**

| Outil | Approche | Annotations | Solveur | Retour |
| --- | --- | --- | --- | --- |
| Clippy | Lints syntaxiques | Aucune | Non | Éditeur |
| Kani | Model checking borné | Harness écrits à la main | Oui | CI |
| Flux | Types raffinés | Signatures annotées | Oui | Compilation |
| Verus, Creusot | Preuve déductive | Spécifications et preuves | Oui | CI |
| Cet outil | Inférence de domaines | Optionnelles | Non | Éditeur, incrémental |

L’outil ne remplace pas ces vérifieurs. Il vise le créneau qu’ils laissent : des contrats inférés automatiquement, un verdict immédiat, aucune preuve à écrire.

## Modèle des domaines

Le domaine d’une fonction est un ensemble de tuples de paramètres, décrit par des contraintes symboliques. Les paramètres sont traités ensemble et non un par un : le domaine de `add(a, b)` est une région du plan `(a, b)`, pas un intervalle pour `a` et un autre pour `b`.

**Deux rôles distincts**

| Rôle | Forme | Exemple | Calcul |
| --- | --- | --- | --- |
| Contrat | Contraintes symboliques sur les paramètres | `MIN <= a + b <= MAX` | Substitution, en passe arrière |
| Vérification | Intervalles et unions d’intervalles par variable | `u` dans `0..=10` et `w` dans `0..=100`, donc `u + w` dans `0..=110` | Évaluation de l’expression en arithmétique d’intervalles |
| Précision supplémentaire, facultative | Octogones : contraintes `±x ±y <= c` | `i < len` conservé dans une boucle | Fermeture de matrice, temps polynomial |

Aucune de ces opérations ne demande de solveur. Avant l’évaluation, les expressions linéaires sont normalisées, de sorte que `x - x` vaut `0` et non un intervalle large. Une contrainte que l’évaluation ne parvient pas à établir est refusée : l’utilisateur ajoute une garde, un `requires` plus étroit ou une opération vérifiée.

**Conditions exigées par opération (extrait)**

| Opération | Condition de validité |
| --- | --- |
| `a + b` | `MIN <= a + b <= MAX` |
| `a - b` non signé | `a >= b` |
| `a * k`, `k > 0` constant | `MIN / k <= a <= MAX / k` |
| `-a` | `a != MIN` |
| `a / b`, `a % b` | `b != 0`, et pas (`a == MIN` et `b == -1`) |
| `a << n`, `a >> n` | `n < bits` |
| `x as T` | `T::MIN <= x <= T::MAX` |
| `t[i]` sur tableau ou slice | `i < len(t)` |
| `t[a..b]` sur tableau ou slice | `a <= b <= len(t)` |
| `x.unwrap()`, `x.expect(..)` | `x` est `Some` ou `Ok` |
| `assert!(c)`, `debug_assert!(c)` | `c` |
| `panic!()`, `unreachable!()` | Point jamais atteint |

**Structures de données**

Chaque structure est abstraite par ses attributs numériques, ce qui ramène tout au même domaine :

- `v.push(x)` donne `len(v') = len(v) + 1`.
- La concaténation donne `len(r) = len(a) + len(b)`.
- `v.pop()` exige `len(v) >= 1` pour un résultat `Some`.

Ces règles ne se lisent pas dans le code analysé. `v[i]` sur un `Vec` et `for i in 0..n` sont, dans le MIR, des appels à la bibliothèque standard, qui est précompilée et repose sur du code `unsafe`. L’outil s’appuie donc sur des modèles écrits à la main pour les fonctions de la bibliothèque standard qu’il supporte. Ces modèles font partie de la base de confiance.

**Sens des approximations**

La sûreté de l’outil repose sur deux règles opposées :

- L’analyse arrière sous-approxime : le domaine inféré est toujours inclus dans le domaine réellement sûr.
- L’analyse avant sur-approxime : l’ensemble de valeurs calculé contient toujours les valeurs réellement possibles.

Quand une union dépasse N morceaux, l’analyse arrière en retire et l’analyse avant les fusionne. Les deux pertes de précision vont dans le sens du refus, jamais de l’acceptation à tort. L’élargissement, qui extrapole vers le haut, ne sert qu’à la passe avant.

**Inférence par substitution**

La passe arrière obtient les contraintes par substitution, ce qui est exact pour le code sans boucle. Si `double(y)` exige `y <= MAX/2` et que `y = x + 10`, la contrainte devient `x + 10 <= MAX/2`. Pour `fn add(a: i32, b: i32) -> i32 { a + b }`, le contrat est `MIN <= a + b <= MAX`, sans choix arbitraire entre plusieurs intervalles possibles.

**Branches.** Le domaine exact d’un `if/else` est « la condition est vraie et la première branche est valide, ou elle est fausse et la seconde l’est ». L’outil le traite en deux temps :

1. Dans chaque branche, il retire les contraintes déjà garanties par la condition. Après `if x <= MAX/2`, la contrainte `x <= MAX/2` de `x * 2` disparaît. C’est ce qui rend les gardes efficaces.
2. Il conserve deux formes du résultat. La forme précise garde chaque contrainte restante avec sa condition, jusqu’à un plafond. La forme rapide est l’intersection des contraintes des deux branches : elle est toujours sûre, mais plus restrictive.

À chaque site d’appel, la forme rapide est testée d’abord, et la forme précise seulement si elle échoue. Au-delà du plafond, seule l’intersection est conservée. Dix `if` successifs donnent mille chemins en forme précise et une seule intersection.

Le contrat d’une fonction ne dépend jamais de ses appelants. Seul l’ordre des tests à un site d’appel est optimisé.

Les plafonds (nombre de contraintes gardées, nombre de morceaux d’une union) se fixent par des mesures sur des crates réelles, et non a priori.

**Arithmétique des bornes.** Les bornes des domaines sont des entiers mathématiques, calculés en précision arbitraire. Une borne comme `MAX + 10` sur `u64` ou `u128` doit pouvoir s’écrire sans déborder elle-même.

**Interface**

Le moteur sépare deux interfaces. Le langage des contraintes couvre les expressions, la substitution et la normalisation. Le domaine de vérification est un trait Rust qui expose l’évaluation d’une expression, l’inclusion, l’union et l’élargissement pour les boucles. Passer des intervalles aux octogones ne touche que le second.

## Contrats

Chaque fonction porte un contrat fait d’un domaine d’entrée et d’un domaine de sortie. Les appelants ne voient que ce contrat, jamais le corps.

| Domaine | Origine | Rôle |
| --- | --- | --- |
| Inféré | Calculé par l’outil à partir du corps | Ce qui est prouvé sûr |
| Déclaré | `requires` écrit par le développeur, optionnel | Ce que la fonction s’engage à accepter |
| Effectif | Le déclaré s’il existe, sinon l’inféré | Ce que les appelants doivent respecter |
| De sortie | Calculé par l’analyse avant sur le domaine effectif | Les valeurs que la fonction peut renvoyer |

**Règle de compatibilité.** Le domaine déclaré doit être inclus dans le domaine inféré. Le développeur peut restreindre, jamais élargir.

```rust
// Accepté : 0..=MAX/2 est inclus dans MIN/2..=MAX/2
#[requires(0 <= x && x <= i32::MAX / 2)]
fn double(x: i32) -> i32 { x * 2 }

// Refusé : 0..=MAX dépasse le domaine inféré
#[requires(0 <= x)]
fn double(x: i32) -> i32 { x * 2 }
```

**Sémantique des contrats.** Les expressions d’un `requires` s’évaluent en entiers mathématiques, pas en arithmétique machine. `#[requires(a + b <= i32::MAX)]` signifie ce qu’il dit, sans que `a + b` puisse déborder dans le contrat lui-même.

**Élargir un domaine.** La seule voie est une garde à l’exécution ou une opération vérifiée. Il n’existe pas d’instruction `assume` : aucune hypothèse non prouvée ne peut entrer dans le programme.

```rust
// Domaine inféré : tout i32, grâce à la garde
fn double(x: i32) -> Option<i32> { x.checked_mul(2) }
```

**Stabilité.** Un `requires` sert d’amortisseur. Tant que le corps évolue en gardant un domaine inféré qui contient le déclaré, le contrat effectif ne change pas et aucun appelant n’est touché. Sans `requires`, toute modification du corps peut changer le contrat : l’outil le signale alors sur la fonction modifiée comme un changement de contrat, avant de revérifier les appelants.

**Relations entre entrée et sortie.** Un domaine de sortie réduit à un ensemble de valeurs ne suffit pas : dans `let i = find(&v); v[i]`, il faut savoir que le résultat est inférieur à `len(v)`. À partir de l’étape des relations, le domaine de sortie peut donc mentionner les paramètres. Une fonction récursive doit déclarer son domaine de sortie.

**Invariants de type.** Un type peut porter un domaine sur ses champs privés, par exemple « le champ de `Volume` est dans `0..=100` ». L’outil vérifie l’invariant à chaque constructeur et à chaque fonction du module qui modifie le champ, puis le suppose partout ailleurs. Sans ce mécanisme, une valeur validée perdrait son domaine dès qu’elle est rangée dans une structure.

**Racines du graphe d’appels.** Les points d’entrée (`main`, gestionnaires d’événements) doivent avoir pour domaine tout leur type, puisque personne ne vérifie leurs appelants. Le domaine effectif d’une fonction `pub` fait partie de l’interface publique de la crate. Un domaine inféré vide est une erreur rapportée sur la fonction elle-même.

**Forme et emplacement**

| Quoi | Où | Raison |
| --- | --- | --- |
| `requires`, `ensures`, invariants de type | Attributs dans le code | Relus dans le même diff que le code, suivis par les renommages |
| Préconditions de confiance sur du code externe | Fichier séparé, versionné | Une crate tierce ne s’annote pas ; le fichier s’audite d’un coup d’œil |
| Contrats inférés | Cache local, hors dépôt | Ils se recalculent |
| Contrats effectifs des fonctions `pub` | Fichier versionné, régénéré par l’outil, en option | Un changement de contrat public apparaît en revue de code, comme un changement de `Cargo.lock` |

Une commande affiche le contrat de n’importe quelle fonction.

**Langage des expressions.** Un contrat n’utilise que ce que l’outil sait vérifier : paramètres, littéraux entiers, constantes comme `i32::MAX`, `+`, `-`, multiplication par une constante, comparaisons, `&&`, `||`, `x.len()`, `x.is_some()` et `x.is_ok()`. Toute autre expression est refusée avec un message explicite.

**Contrats natifs de Rust.** Les attributs reprennent les noms `requires` et `ensures` des contrats natifs, encore expérimentaux, sans en dépendre. Écart connu : les contrats natifs s’exécutent en arithmétique machine, alors que ceux de l’outil s’évaluent en entiers mathématiques.

**Vérification à l’exécution.** Une option de compilation transforme chaque `requires` en `debug_assert!`, calculé en type élargi. Une assertion qui se déclenche sur un programme validé par l’outil révèle un bug du moteur.

## Analyse

L’analyse combine deux passes par fonction, sur la représentation intermédiaire MIR du compilateur. Les opérations arithmétiques et les accès aux tableaux et aux slices y sont explicites. Les accès à un `Vec` et les itérations y apparaissent comme des appels à la bibliothèque standard, traités par des modèles.

**Passe arrière : inférer le domaine d’entrée.** On part de chaque opération à risque et de chaque appel, et on remonte la contrainte jusqu’aux paramètres.

**Passe avant : vérifier les sites d’appel et calculer la sortie.** On part du domaine effectif des paramètres et on propage les valeurs possibles. À chaque appel, les arguments doivent tomber dans le domaine effectif de l’appelé.

**Exemple**

```rust
fn f(x: i32) -> i32 { double(x + 10) }
```

- Arrière : `double` exige `MIN/2 ..= MAX/2`, donc `x + 10` doit y tomber, donc `f` exige `MIN/2 - 10 ..= MAX/2 - 10`.
- Avant : pour `x` dans ce domaine, `double` reçoit `MIN/2 ..= MAX/2`, ce qui est inclus dans son contrat. La sortie de `f` est le domaine de sortie de `double`.

**Branches.** Une condition raffine le domaine dans chaque branche. Après `if x <= i32::MAX / 2`, la branche vraie connaît cette borne. C’est ce qui rend les gardes efficaces.

**Ordre de calcul.** L’inférence va de bas en haut sur le graphe d’appels : les fonctions feuilles d’abord, puis leurs appelants. Les fonctions mutuellement récursives sont traitées par groupe et demandent un contrat déclaré.

**Boucles.** Une boucle demande un point fixe avec élargissement. Tant que cette étape n’est pas livrée, une fonction contenant une boucle dont le corps fait de l’arithmétique est refusée, sauf si elle utilise des opérations vérifiées.

**Incrémentalité**

L’outil stocke un résumé par fonction : son contrat effectif et son domaine de sortie.

1. Une fonction est modifiée : elle seule est réanalysée.
2. Si son résumé est identique à l’ancien, le calcul s’arrête.
3. Sinon, ses appelants directs sont réanalysés avec le nouveau résumé : leur propre domaine est inféré de nouveau, puis leurs sites d’appel revérifiés.
4. La remontée continue tant que des résumés changent.

L’analyse par domaines est peu coûteuse, mais elle n’est pas seule dans la boucle. L’extraction du MIR passe par le compilateur et, avec Charon, porte sur une crate entière. Le délai perçu dans l’éditeur dépendra d’abord de cette extraction, à mesurer dès l’étape 0.

**Diagnostic.** L’inférence repousse chaque contrainte vers les appelants, donc une erreur apparaît là où la remontée s’arrête : sur un `requires` déclaré trop large, sur une racine, ou sur une valeur venue de l’extérieur. Ce point peut être loin de l’opération en cause. Le message donne donc les deux domaines, les issues possibles et la chaîne d’appels jusqu’à l’opération d’origine :

```text
erreur : l'argument de `double` peut sortir de son domaine
  valeurs possibles : 0 ..= 2_000_000_000
  domaine exigé    : -1_073_741_824 ..= 1_073_741_823
  issues : restreindre le `requires` de `f`, ajouter une garde, ou utiliser `checked_mul`
```

## Frontières et code externe

Une valeur qui entre dans le programme a pour domaine tout son type, et ne peut atteindre un calcul qu’après une validation explicite.

**Entrées du programme**

- La passe arrière remonte jusqu’au point de lecture et y calcule le domaine exigé par tout ce qui suit.
- L’outil vérifie que la validation écrite couvre ce domaine. À terme, il peut la générer.
- Le développeur choisit le comportement hors domaine : renvoyer une erreur, ou borner la valeur. Le choix est toujours explicite, parce que borner modifie silencieusement la donnée.
- La forme recommandée est un type dédié avec `TryFrom`. La valeur brute et la valeur validée ont alors deux types distincts.

```rust
struct Volume(u8); // domaine : 0..=100

impl TryFrom<u8> for Volume {
    type Error = HorsDomaine;
    fn try_from(v: u8) -> Result<Self, Self::Error> {
        if v <= 100 { Ok(Volume(v)) } else { Err(HorsDomaine) }
    }
}
```

Ce type repose sur un invariant de type : le champ est privé, et l’outil vérifie que seul `try_from` peut le construire.

**Dépendances**

Cargo compile les crates tierces depuis leurs sources, donc l’outil peut les analyser comme le code du projet. La bibliothèque standard fait exception : elle est précompilée, et couverte par des modèles. Trois autres cas restent opaques :

| Cas | Traitement des arguments | Traitement de la valeur de retour |
| --- | --- | --- |
| Code `unsafe` | Précondition de confiance, si déclarée | Domaine complet du type |
| FFI | Précondition de confiance, si déclarée | Domaine complet du type |
| Construction non supportée | Refus, ou précondition de confiance | Domaine complet du type |

Les préconditions de confiance vivent dans un fichier séparé du code, versionné et auditable. Aucune postcondition n’est admise sans preuve : une valeur renvoyée par du code opaque se revalide comme une entrée réseau.

Un argument passé par `&mut` à du code opaque repasse lui aussi au domaine complet de son type après l’appel.

**Rapport de couverture.** L’outil produit la part du graphe d’appels prouvée et la liste des appels qui reposent sur une précondition de confiance. La limite de la garantie est ainsi mesurable et suivie dans le temps.

## Réécriture et optimisation

Plusieurs écritures d’une même intention ont des domaines et des coûts différents, et l’outil s’en sert pour corriger et pour accélérer.

**Intentions et variantes.** Une intention, par exemple « moyenne de deux entiers », regroupe quelques variantes écrites à la main. Chaque variante a un domaine de validité, un coût relatif et un domaine sur lequel elle est équivalente aux autres. Une fonction est rattachée à une intention par un attribut dédié, distinct des traits : un trait fixe ce que toutes les implémentations acceptent au minimum, alors que les variantes ont des domaines volontairement plus étroits. L’outil vérifie le domaine d’une variante. Il ne vérifie pas qu’elle calcule la même chose que les autres : ce sont deux questions séparées.

| Intention | Forme | Domaine de validité | Remarque |
| --- | --- | --- | --- |
| Moyenne de deux entiers | `(a + b) / 2` | `MIN <= a + b <= MAX` | Forme naïve |
| Moyenne de deux entiers | `a + (b - a) / 2` | `a <= b`, et `b - a` sans dépassement | Égale à la première de façon certaine pour `0 <= a <= b` |

L’exemple montre le piège central : les deux formes peuvent diverger quand la somme est négative, parce que la division entière tronque vers zéro. Le domaine d’équivalence d’une règle se vérifie donc au site d’appel comme n’importe quel contrat.

**Trois usages**

- **Correction.** Quand l’outil refuse un appel, il propose une variante de la même intention dont le domaine couvre les valeurs du site d’appel.
- **Optimisation.** Quand un domaine est prouvé, l’outil propose la variante la moins coûteuse qui reste valide, par exemple `+` à la place de `checked_add`. L’analyse par instanciation fournit pour chaque site d’appel les types et les domaines nécessaires à ce choix.
- **Précision flottante.** Une accumulation `x += dx` répétée `n` fois peut devenir `x0 + n * dx`, plus précise. Cette famille change le résultat numérique : elle reste une suggestion, jamais une transformation appliquée automatiquement.

**Garde-fous**

- **Le choix s’écrit dans le code source.** L’outil émet une suggestion avec correction automatique, que le développeur accepte. Aucune sélection invisible à la compilation : la variante retenue est lue, relue, et revérifiée à chaque analyse.
- **Le nombre de variantes est fini et déclaré.** L’outil choisit parmi les variantes existantes et n’en génère pas.
- **L’équivalence a trois niveaux de preuve.** Admise et listée dans le fichier de confiance, testée par propriétés, ou prouvée par Kani en intégration continue. Le rapport indique le niveau de chaque variante. L’utilisateur n’exécute jamais de solveur dans sa boucle de travail.

**Limite sur `unsafe`.** Remplacer `v[i]` par `get_unchecked` est exclu des premières versions. Tant que l’accès reste vérifié, une erreur du moteur donne au pire une panique. Avec `get_unchecked`, elle donnerait un comportement indéfini. Cette optimisation n’est envisageable qu’une fois le moteur contre-vérifié de façon indépendante.

La conversion entre forme itérative et forme récursive, présente dans le projet d’origine, est repoussée après les étapes de la feuille de route.

## Architecture

Le projet s’appelle `estran`, du nom de la bande de rivage comprise entre la marée basse et la marée haute : un espace entre deux bornes. La sous-commande est `cargo estran`, et les crates sont préfixées `estran-`. Le code est publié sous double licence MIT et Apache-2.0.

L’outil est un espace de travail Cargo de cinq crates au départ, dont une seule dépend du compilateur.

| Crate | Rôle | Dépend de rustc |
| --- | --- | --- |
| `domains` | Types de domaines et leurs opérations (trait, intervalles, unions, octogones) | Non |
| `ir` | Représentation interne simplifiée : fonctions, blocs, opérations, appels | Non |
| `analysis` | Passes arrière et avant, résumés, incrémentalité, diagnostics | Non |
| `frontend` | Extraction du MIR vers `ir` | Oui, isolée ici |
| `cli` | Sous-commande Cargo, rapport de couverture | Non |

Une sixième crate, `std-models`, s’ajoute à l’étape des longueurs. Elle contient les modèles des fonctions de la bibliothèque standard, sans dépendance au compilateur.

Une crate de macros, `contracts`, fournit les attributs `requires`, `ensures`, l’invariant de type, le rattachement à une intention et la dérogation. Ces attributs ne génèrent aucun code par défaut.

**Chaîne de traitement**

1. `frontend` extrait le MIR du projet et le traduit vers `ir`.
2. `analysis` construit le graphe d’appels et calcule les résumés de bas en haut.
3. Les résumés sont stockés sur disque, indexés par fonction et par empreinte du corps.
4. `cli` affiche les diagnostics et le rapport.

**Choix structurants**

- **Extraction du MIR.** Charon en premier, parce qu’il exporte le programme dans un fichier et évite de dépendre de l’API interne instable de rustc. Un driver rustc dédié reste possible plus tard, sans toucher aux autres crates.
- **Deux vitesses.** L’analyse par domaines tourne à chaque modification. Kani reste optionnel, en intégration continue : l’outil peut exporter ses contrats en `kani::requires` pour une contre-vérification indépendante.
- **Éditeur.** L’intégration à l’éditeur passe par un serveur LSP, après la ligne de commande.

**Réserves sur Charon, à lever par un prototype à l’étape 0.** Charon est lui-même lié à une version nightly précise du compilateur. Il exporte une crate entière à chaque exécution. Sa documentation décrit une passe qui reconstruit les opérations faillibles et retire les vérifications dynamiques du MIR : l’outil doit donc recalculer ses conditions à partir des opérations. Si ces points bloquent, un driver rustc dédié prend le relais.

**Tests de sûreté.** Chaque fonction de transfert est testée par propriétés : on tire des valeurs dans le domaine inféré, on exécute l’opération réelle, et elle ne doit jamais déborder. Ce test est la première défense contre une erreur dans le moteur.

**Mesure sur du code réel.** L’outil est lancé régulièrement sur quelques crates publiques, et les refus sont comptés par catégorie. Un taux élevé dû à une règle se discute. Un taux élevé dû à l’imprécision de l’analyse indique où travailler le moteur. Ces mesures fixent aussi les plafonds et révèlent les cas d’explosion combinatoire.

## Base de confiance

La garantie de l’outil dépend de quatre éléments qu’il ne prouve pas lui-même.

| Élément | Risque | Parade |
| --- | --- | --- |
| Le moteur d’analyse | Une fonction de transfert fausse accepte du code dangereux | Tests par propriétés, `requires` exécutés en `debug_assert!`, contre-vérification Kani en CI |
| Les modèles de la bibliothèque standard | Un modèle faux de `push`, `pop`, `index` ou `checked_add` | Modèles courts, testés contre l’exécution réelle, repris des contrats de la vérification de std quand ils existent |
| Les variantes admises sans preuve | Deux variantes déclarées équivalentes qui ne le sont pas | Niveau de preuve affiché dans le rapport, tests par propriétés par défaut |
| Le fichier de préconditions de confiance | Une précondition trop large sur du code opaque | Fichier séparé, relu, listé dans le rapport |
| Les dérogations | Une règle levée là où elle protégeait | Locales, explicites, listées dans le rapport |
| L’extraction du MIR | Un écart entre le MIR analysé et le code compilé | Même compilateur, même cible, mêmes `cfg`, features et profil pour l’analyse et la compilation |

## Feuille de route

Chaque étape s’ajoute à la précédente sans la remettre en cause. L’outil devient utilisable sur du code réel à partir de l’étape 5, quand les boucles et les collections sont couvertes. Les étapes 1 à 4 servent à valider le modèle sur des exemples.

| Étape | Contenu | Critère de sortie |
| --- | --- | --- |
| 0. Socle | Dépôt git, espace de travail Cargo, CI, prototype d’extraction du MIR avec instanciations | Le MIR d’un exemple s’affiche via `ir` ; les réserves sur Charon sont levées ou le driver est choisi ; le temps d’extraction est mesuré |
| 1. Entiers | Contraintes symboliques, substitution, vérification par intervalles et unions, branches, appels directs, règles de dépassement et de conversion, `assert!` numérique, motif `checked_op(..).unwrap()`, crate de macros, sans boucle | `double`, `f(x) = double(x + 10)` et `add(a, b)` reçoivent le bon contrat ; `a / b` infère `b != 0` ; `x.checked_mul(2).unwrap()` est traité comme `x * 2` |
| 2. Résumés | Stockage sur disque, incrémentalité, résumés par instanciation, invariants de type, racines, fichier versionné des fonctions `pub` | Une modification ne réanalyse que le nécessaire ; `Volume` conserve son domaine dans une structure |
| 3. Précision | Relations entre entrée et sortie, octogones si les mesures les justifient | `let i = find(&v)` conserve `i < len(v)` |
| 4. Boucles | Point fixe, élargissement en passe avant, invariant déclaré en passe arrière | Un compteur borné est accepté sans annotation |
| 5. Longueurs et variantes | Tableaux, slices, `Vec`, modèles de la bibliothèque standard, abstraction de `Option` et `Result` ; les paniques non prouvées deviennent des refus | Un accès `v[i]` dans une boucle et un `unwrap` sont prouvés ou refusés avec leurs issues |
| 6. Frontières | Validation des entrées, préconditions de confiance, contrats sur traits pour les appels dynamiques, dérogations, rapport de couverture | Un programme lisant un entier externe est vérifié de bout en bout |
| 7. Réécriture | Intentions et variantes, suggestions avec correction automatique | L’exemple de la moyenne reçoit une suggestion correcte |
| 8. Éditeur | Serveur LSP | Le diagnostic apparaît à la sauvegarde |

Jusqu’à l’étape 5, les paniques explicites hors des motifs reconnus sont comptées dans le rapport et non refusées. C’est la seule tolérance temporaire par rapport à la règle finale.

## Questions ouvertes

- [ ] Quelle syntaxe pour l’attribut de dérogation, et à quelle granularité (fonction, module, crate) ?
- [ ] Quelle syntaxe pour rattacher une variante à une intention ?
- [ ] Quels plafonds pour le nombre de contraintes gardées et le nombre de morceaux d’une union ? À fixer par mesure.
- [ ] Les flottants entrent-ils dans le modèle des domaines, ou restent-ils limités à la réécriture ?
- [ ] Comment réduire l’écart avec les contrats natifs de Rust sur l’arithmétique des expressions ?
