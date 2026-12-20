# estran

`estran` est un vérificateur de domaines de validité pour Rust. Pour chaque
fonction, il infère l'ensemble des entrées pour lesquelles aucune opération ne
sort de son domaine (dépassement arithmétique, division par zéro, accès hors
bornes, conversion `as` avec perte, panique atteignable), puis vérifie chaque
site d'appel contre le contrat de l'appelé.

Projet open source de Cédric Menet, mené aussi pour monter en compétences.
Explique tes choix au lieu de livrer du code sans commentaire.

## À lire avant toute modification

1. `docs/SPEC.md` : la spécification. C'est la référence pour toutes les
   décisions de conception.
2. `docs/step-1-design-notes.md` : ce qu'une revue indépendante a trouvé
   manquant pour l'analyse, et les faits mesurés sur le MIR réel.

## Règles non négociables

Elles viennent de la spec. Si l'une te semble fausse ou bloquante, dis-le à
Cédric et arrête-toi. Ne la contourne pas et ne la change pas de toi-même.

- **Strict.** L'outil refuse tout ce qu'il ne sait pas prouver. Un « prouvé »
  faux est le pire bug possible. Dans le doute, le verdict est le refus ou
  « inconnu », jamais l'acceptation.
- **Aucun solveur SMT** dans la boucle de l'utilisateur. Chaque décision est
  un algorithme déterministe.
- **Entiers mathématiques.** Bornes et constantes sont des `BigInt`, jamais
  des entiers machine.
- **Indépendance du profil.** Les conditions sont dérivées des opérations et
  de leurs types, jamais des assertions du MIR. Le verdict ne dépend pas de
  debug ou release.
- **Sémantique arrêtée** (détails dans la spec) : dépassement toujours refusé ;
  `x as T` exige que la valeur soit représentable dans `T` ; une panique
  explicite est une sortie de domaine ; les génériques sont analysés par
  instanciation ; un appel dynamique a par défaut le domaine complet.
- **Un contrat ne peut qu'être restreint.** Pas d'instruction `assume`. Le
  repli, si une règle est trop contraignante, est une dérogation explicite et
  locale, listée dans le rapport.
- **Seule `estran-frontend` dépend du compilateur.** Les autres crates restent
  du Rust stable ordinaire.
- `unsafe` est interdit dans tout l'espace de travail.

## Façon de travailler

- Une branche par sujet. Pas de commit direct sur `main`, pas de push ni de
  fusion sans l'accord de Cédric.
- Avant de proposer une fusion, ces trois commandes doivent passer :

  ```sh
  cargo fmt --all --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```

- Tout code qui touche à la sûreté (fonctions de transfert, vérification de
  contraintes, table des opérations faillibles) est accompagné de tests par
  propriétés qui le comparent à l'exécution réelle ou à un modèle par force
  brute.
- Ce même code passe par une revue adverse indépendante avant fusion : un
  agent qui ne l'a pas écrit cherche des contre-exemples en exécutant des
  tests, pas seulement en lisant.
- Dans tes comptes rendus, distingue ce qui a été vérifié par exécution, ce
  qui a été lu, et ce qui est supposé. Ne dis pas qu'une commande passe sans
  l'avoir lancée.
- Code, commentaires et messages de commit en anglais. Échanges avec Cédric
  en français.
- Tout élément public a un commentaire de documentation (`missing_docs` est
  un avertissement et la CI échoue sur les avertissements).

## État au 20 décembre 2026

| Crate | État |
| --- | --- |
| `estran-domains` | Expressions linéaires, intervalles, unions d'intervalles, contraintes à verdict ternaire. Testée et revue. |
| `estran-ir` | Représentation interne, opérations faillibles explicites, affichage, validation structurelle. Testée et revue. |
| `estran-examples` | Une fonction par cas de la spec. |
| `estran-contracts` | Attributs `requires` et `ensures`, sans effet sur le code. |
| `estran-analysis` | Vide. |
| `estran-frontend` | Vide. |
| `cargo-estran` | Affiche un message, n'analyse rien. Publiable : version 0.0.0 destinée à réserver le nom sur crates.io. |
| `estran` | Documentation seule, aucun code. Publiable : version 0.0.0 destinée à réserver le nom sur crates.io. |

L'outil ne vérifie donc encore aucun programme.

Seules `estran` et `cargo-estran` sont publiables ; les autres crates gardent
`publish = false`. `cargo publish` n'est lancé que par Cédric : de ton côté,
toujours avec `--dry-run`.

Les 124 tests passent sous Linux (environnement distant) et sur la machine de
Cédric (Windows, rustc 1.100.1), confirmé le 20 décembre 2026. La version
minimale de Rust est 1.100 (`rust-version` dans `Cargo.toml`), vérifiée par le
job `msrv` de la CI ; le job principal suit `stable`. Elle pourra être
abaissée sur demande, jamais relevée sans raison.

Charon n'a jamais été exécuté. Tout ce que les notes en disent vient de la
lecture de son dépôt.

## Prochaines tâches, dans l'ordre

1. ~~**Confirmer l'existant en local.**~~ Fait le 20 décembre 2026.
2. **Prototype d'extraction du MIR** (fin de l'étape 0 de la feuille de
   route). Faire passer `estran-examples` par Charon et répondre, preuves à
   l'appui, aux quatre questions de la spec :
   - l'outil s'installe-t-il et tourne-t-il sur cette machine (Windows, ou
     WSL s'il le faut) ;
   - fournit-il le code après instanciation des génériques ;
   - que fait-il des vérifications de dépassement, et chaque opération
     faillible reste-t-elle reconnaissable ;
   - combien de temps prend l'extraction.

   Si Charon bloque, évaluer un driver rustc dédié. Garder l'extraction
   derrière une interface remplaçable dans `estran-frontend`. Livrable : une
   fonction de `estran-examples` affichée sous la forme de `estran-ir`.
3. **Couche de formules** dans `estran-domains` (conjonction, disjonction,
   gardes, atomes pour les longueurs et les variantes). C'est une décision de
   conception : proposer des options à Cédric et attendre son choix avant
   d'écrire le code.
