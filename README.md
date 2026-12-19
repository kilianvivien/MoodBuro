<p align="center">
  <img src="assets/app-icon.png" width="112" alt="MoodBuro" />
</p>
<h1 align="center">MoodBuro</h1>
<p align="center">
  <strong>Français</strong> · <a href="README.en.md">English</a>
</p>
<p align="center">
  Vos cours Moodle, vos échéances et vos fichiers dans une application pour Mac.
</p>
<p align="center">
  <a href="https://github.com/kilianvivien/MoodBuro/releases/latest"><strong>Télécharger pour macOS</strong></a> ·
  <a href="https://github.com/kilianvivien/MoodBuro/releases">Notes de version</a> ·
  <a href=".github/HISTORY.fr.md">Historique en français</a>
</p>

MoodBuro affiche le site Moodle de votre établissement et l’intègre à macOS. Ouvrez un cours épinglé depuis le Dock, retrouvez une activité avec Spotlight ou consultez un document enregistré sans connexion. Vous pouvez ajouter plusieurs établissements et utiliser l’interface en français ou en anglais.

## Installation et première connexion

Le DMG universel contient les versions **Apple Silicon et Intel**. La version minimale configurée est **macOS 12**.

1. Téléchargez le fichier `.dmg` et `SHA256SUMS.txt` depuis la [dernière version stable](https://github.com/kilianvivien/MoodBuro/releases/latest).
2. Dans le dossier de téléchargement, exécutez `shasum -a 256 MoodBuro_*_universal.dmg`. Vérifiez que le résultat correspond à la ligne du même fichier dans `SHA256SUMS.txt`.
3. Ouvrez le DMG et glissez **MoodBuro** dans **Applications**. Si vous remplacez une ancienne version, quittez-la d’abord avec ⌘Q.
4. Lancez MoodBuro, saisissez l’adresse Moodle de votre établissement et connectez-vous sur sa page habituelle.

> [!IMPORTANT]
> MoodBuro utilise une signature ad hoc et n’est pas notarié par Apple. Lors de la première ouverture, macOS peut demander une autorisation dans **Réglages Système → Confidentialité et sécurité**.

Depuis la version 0.2.0, les mises à jour sont disponibles dans **Réglages → Général**. Pour lancer une recherche manuelle dans la version actuelle, choisissez **MoodBuro → Vérifier les mises à jour**.

## Au quotidien

| Pour… | Dans MoodBuro |
| --- | --- |
| Retrouver un cours | Appuyez sur ⌘K pour chercher un cours ou une activité. Ajoutez la page ouverte aux signets avec ⌘D. |
| Préparer la semaine | Consultez les échéances dans l’agenda, activez les rappels locaux ou exportez les événements au format ICS. Les rappels sont désactivés par défaut. |
| Suivre les échanges | Ouvrez une notification Moodle ou marquez-la comme lue depuis macOS. Le Dock et la barre des menus affichent le nombre de notifications non lues. |
| Travailler hors connexion | Enregistrez les fichiers de cours de votre choix et actualisez-les manuellement. MoodBuro conserve vos modifications locales et les versions précédentes. |
| Préparer un devoir | Sélectionnez un fichier dans le Finder et utilisez le menu **Services** pour créer un brouillon. Vous décidez quand l’envoyer. |

**Pour le Moodle de l’INSP**, ouvrez un PDF compatible avec InspCal via **Ouvrir comme emploi du temps**. Choisissez votre groupe, vérifiez les séances et enregistrez la semaine. Vous pourrez la consulter hors connexion ou la synchroniser avec Calendrier.

## Raccourcis utiles

| Action | Raccourci |
| --- | --- |
| Ouverture rapide | ⌘K |
| Ajouter la page aux signets | ⌘D |
| Assistant IA | ⇧⌘A |
| Notifications · Cours · Agenda | ⌘1 · ⌘2 · ⌘3 |
| Réglages | ⌘, |
| Quitter | ⌘Q |

Fermer la fenêtre la masque et laisse le suivi des notifications et des rappels actif. **Quitter** arrête l’application. Si Moodle limite temporairement la connexion automatique après un redémarrage, la barre d’outils explique l’attente et indique l’heure du prochain essai.

## Confidentialité et assistant IA

- **Connexion.** Vous saisissez votre mot de passe sur la page de votre établissement. MoodBuro conserve les jetons et les clés d’API dans le trousseau macOS. À partir de macOS 14, chaque organisation dispose de son propre profil WebKit persistant.
- **Données locales.** Spotlight indexe les titres en cache, sans le contenu des fichiers. Le retrait d’une organisation efface ses identifiants et métadonnées. Les téléchargements sont conservés par défaut. Sur les anciennes versions de macOS, des sessions SSO partagées peuvent subsister.
- **Assistant facultatif.** Utilisez votre propre clé Albert API ou Mistral AI. Si vous joignez du contexte Moodle, le fournisseur reçoit les données consultées. MoodBuro garde la conversation en mémoire jusqu’à ce que vous quittiez l’application et demande confirmation avant de modifier des données ou d’enregistrer un fichier.
- **Recherche Web avec Mistral.** Seule la requête est envoyée au service de recherche. Si vous avez joint du contexte Moodle, vous validez chaque requête avant son envoi.

## Développement

Sur Mac, installez les outils en ligne de commande Xcode, Node.js ≥ 22.12.0, pnpm 9.15.9, Python 3 et Rust via rustup. La version de Rust est fixée dans [rust-toolchain.toml](rust-toolchain.toml).

```sh
git clone https://github.com/kilianvivien/MoodBuro.git
cd MoodBuro
pnpm install --frozen-lockfile
python3 scripts/prepare-inspcal-pdfium.py
pnpm tauri dev
```

`pnpm dev` lance seulement l’interface web. La connexion Moodle et le stockage sécurisé nécessitent Tauri. Le mode de démonstration `http://127.0.0.1:1420/?mac&demo` utilise des données fictives en mémoire, sans connexion réelle.

<details>
<summary>Vérifications locales</summary>

```sh
pnpm lint
pnpm format:check
pnpm test
pnpm build
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/check-security.py
```

</details>

## Architecture

```text
apps/shell/          React · TypeScript · Vite · Zustand · interface FR/EN
src-tauri/           Fenêtres natives, menus, commandes et permissions
crates/md-moodle/    Protocole Moodle, HTTP et politiques de navigation
crates/md-secrets/   Trousseau du système
crates/md-store/     Métadonnées SQLite et préférences
crates/md-assistant/ Fournisseurs IA, conversations et outils contrôlés
crates/md-inspcal/   Lecture native des emplois du temps PDF avec InspCal et PDFium
crates/md-notifier/  Décisions de suivi des notifications
crates/md-os/        Adaptateurs système et opérations sur les fichiers
```

## Compatibilité et suite du projet

La distribution actuelle cible macOS. La qualification complète des versions de macOS, de l’exécution sur Intel, des fournisseurs SSO, des notifications natives et de l’accessibilité reste ouverte, de même que la qualification des mises à jour installées. La signature Developer ID et la notarisation ne sont pas prévues. Windows et Linux sont des cibles ultérieures.

Le lecteur PDF utilise un rappel privé de WebKit pour l’enregistrement ; sa compatibilité doit être vérifiée sur les versions de macOS prises en charge. MoodBuro est générique : aucune organisation n’est préconfigurée. Le projet est indépendant de Moodle HQ.

## Licence

[MIT](LICENSE) — © 2026 Kilian Vivien.

## Mises à jour

Les versions macOS sont compilées et signées sur le Mac avec `scripts/release.sh`. Après avoir poussé le tag, ajoutez les fichiers à un brouillon GitHub avec `scripts/release.sh --upload`, puis publiez la version avec `scripts/release.sh --publish`. GitHub Releases héberge toujours le manifeste `latest.json` et les archives universelles signées. Les tags `-beta.N` conservent un flux distinct. Voir les [consignes de publication](README.en.md#update-releases-maintainers).

Réglages → Général permet la recherche automatique au lancement puis toutes les six heures, sa désactivation, la consultation des notes, le suivi du téléchargement, l’installation et le relancement explicites.
