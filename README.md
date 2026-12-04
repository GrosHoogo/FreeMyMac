# BroomMyMac

Application macOS pour voir tout ce qui est installé sur le Mac, comprendre ce qui prend de la place pour rien, et le supprimer proprement et sans risque. Interface sombre inspirée de l'Apple TV (tvOS), 100 % locale : aucune télémétrie, aucun compte, aucune connexion réseau.

## Fonctionnalités

- **Applications** : inventaire réel (Applications, Homebrew, paquets .pkg, App Store, jeux Steam et Epic) avec icône, éditeur, version, taille sur le disque, date d'installation et dernière utilisation (« inconnue » plutôt qu'inventée). Tri, recherche, filtres, dédoublonnage.
- **Tableau de bord** : espace disque, apps les plus lourdes, suggestions « probablement inutiles » avec la raison affichée.
- **Disque** : explorateur de tout le Mac façon Réglages › Stockage : barre de répartition, catégories, arborescence du plus gros au plus petit, mise à la Corbeille avec aperçu.
- **Nettoyage** : caches, Xcode, vieux installeurs, journaux, Homebrew, gros fichiers.
- **Démarrage** : agents et services lancés au démarrage.
- **Désinstallation** : détection des restes (préférences, caches, conteneurs…) avec un niveau de confiance.

## Sécurité

- Rien n'est supprimé sans aperçu et confirmation ; **mode simulation activé par défaut**.
- Fichiers envoyés à la Corbeille, jamais effacés directement (seul « Vider la Corbeille » est définitif, avec confirmation).
- Chaque fichier de réglages `.plist` est copié avant d'être modifié ou mis à la Corbeille (`…/app.broommymac/backups/<plan>/`).
- Droits administrateur seulement pour les éléments système, en une seule demande de mot de passe (fenêtre de macOS).
- Désinstallation : Corbeille, ou `brew uninstall --cask` pour les apps Homebrew ; les jeux Steam/Epic restent à leur lanceur.
- Démarrage : `launchctl disable/enable`, le fichier reste en place.
- Garde-fou unique avant toute action : macOS, iCloud Drive, Mail, Messages, trousseaux, pilotes, runtimes, logiciels de sécurité et BroomMyMac lui-même sont protégés.
- Le frontend ne peut pas fabriquer d'action : il ne transmet que l'identifiant d'un plan préparé et vérifié par le backend.
- Journal de toutes les actions (`~/Library/Application Support/app.broommymac/journal.jsonl`).
- Sans l'accès complet au disque, les dossiers protégés par macOS ne sont pas ouverts (aucune demande d'autorisation intempestive).

## Stack

Tauri 2 · Rust · React 19 · TypeScript · Tailwind CSS 4 · Framer Motion · Zustand. Les types partagés sont générés de Rust vers TypeScript avec `ts-rs` (`src/bindings/`).

## Lancer

Prérequis : macOS 13+, Node.js, Rust (`rustup`).

```bash
npm install
npm run tauri dev        # l'app réelle
npm run dev              # l'interface seule dans un navigateur, avec des données fictives
```

Pour l'accès complet au disque, compilez un paquet `.app` puis autorisez-le dans Réglages Système (BroomMyMac vous guide) :

```bash
npx tauri build --debug --bundles app
open src-tauri/target/debug/bundle/macos/BroomMyMac.app
```

Signé avec un certificat de développeur, l'autorisation survit aux recompilations (sans signature, macOS l'oublie à chaque build) :

```bash
APPLE_SIGNING_IDENTITY="<empreinte du certificat Apple Development>" npx tauri build --debug --bundles app
```

## Tests

```bash
npm test                 # interface (Vitest)
npm run test:rust        # backend (cargo test), régénère aussi src/bindings/
npm run lint             # oxlint
```

Analyses réelles en ligne de commande (lecture seule) :

```bash
cd src-tauri
cargo run --example scan     # inventaire des apps
cargo run --example disk     # arbre du disque et catégories
```

## Structure

```
src/                 interface React
  screens/           Accueil, Applications, Disque, Nettoyage, Démarrage, Journal, Réglages
  components/        cartes tvOS, panneaux, explorateur du disque
  lib/api.ts         client typé (Tauri, ou maquette dans un navigateur)
  bindings/          types générés depuis Rust
src-tauri/src/
  safety/            garde-fou, liste protégée, exécuteur, journal, réglages
  inventory/         inventaire des apps
  scan/              nettoyage, restes, démarrage, arbre du disque
  platform/          accès au système (macOS réel, ou maquette)
  commands/          commandes appelées par l'interface
```
