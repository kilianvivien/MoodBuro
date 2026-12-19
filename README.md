<p align="center">
  <img src="assets/app-icon.png" width="112" alt="Icône MoodBuro" />
</p>
<h1 align="center">MoodBuro</h1>
<p align="center"><strong>Votre Moodle, à sa place sur votre Mac.</strong><br/>Une application de bureau légère pour retrouver le Moodle de votre organisation.</p>
<p align="center">
  <img src="https://img.shields.io/github/v/release/kilianvivien/MoodBuro" alt="Dernière version stable de MoodBuro" />
  <img src="https://img.shields.io/badge/Tauri-2-24c8db" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/interface-FR%20%2F%20EN-007aff" alt="Interface français et anglais" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-green" alt="Licence MIT" /></a>
</p>
<p align="center">Français · <a href="README.en.md">English</a></p>

MoodBuro affiche **le vrai site Moodle** dans une application macOS, avec vos organisations, vos cours et vos outils à portée de main. Vous renseignez l’adresse Moodle de votre organisation et vous vous connectez sur sa propre page.

## Télécharger et installer

**[Télécharger la dernière version de MoodBuro pour macOS](https://github.com/kilianvivien/MoodBuro/releases/latest)**

Le DMG universel contient les versions **Apple Silicon et Intel**, avec macOS 12 comme version minimale configurée. Téléchargez le DMG et `SHA256SUMS.txt`, vérifiez la somme de contrôle, puis glissez MoodBuro dans Applications. Pour une mise à jour, quittez d’abord l’application.

MoodBuro utilise une **signature ad hoc et n’est pas notarié**. macOS peut demander d’autoriser sa première ouverture dans Réglages Système → Confidentialité et sécurité. Depuis la version 0.2.0, recherchez la mise à jour dans Réglages → Général. Pour une première installation ou depuis une version antérieure, installez le DMG manuellement.

## Nouveautés de la version 0.6.0

- Suivez vos téléchargements dans la barre d’outils et les fenêtres Moodle, relancez un transfert annulé et récupérez les fichiers enregistrés avant une interruption.
- Ouvrez vos cours depuis le Dock, retrouvez les titres en cache avec Spotlight et préparez un brouillon depuis le menu Services du Finder.
- Activez l’archivage facultatif dans Réglages → Fichiers. Au retrait d’une organisation, vous pouvez archiver séparément les téléchargements et les copies hors ligne et exporter l’historique.
- Ouvrez les notifications ou marquez-les comme lues depuis macOS. Le menu Aide permet d’exporter un rapport de diagnostic expurgé.

## Correctifs de la version 0.5.3

- La recherche Web de l’Assistant IA fonctionne désormais avec Mistral 5 Flash et Mistral 5 Nano. Ces modèles ne peuvent pas chercher sur le Web eux-mêmes : MoodBuro effectue alors la recherche avec Mistral Small. Comme auparavant, seule la requête de recherche est envoyée.
- Lorsqu’un modèle ne permet pas la recherche Web, la réponse l’indique et propose de choisir un autre modèle Mistral dans Réglages, au lieu de signaler que la recherche Web est indisponible.

## Correctifs de la version 0.5.1

- Lorsqu’une activité comporte une séance par groupe, l’import de l’emploi du temps propose un seul choix de groupe. Si vous choisissez un groupe, seule sa séance figure dans votre agenda. Sans réponse, toutes les séances sont conservées.
- Les simulations de négociation qui présentent les rôles sur des lignes distinctes les proposent comme choix de groupe, avec la salle et les accompagnateurs propres à chaque rôle.

## Nouveautés de la version 0.5.0

- **Recherche Web facultative avec Mistral AI.** Activez **Rechercher sur le Web** dans Réglages › Assistant IA pour que les réponses citent des pages Web publiques. MoodBuro n’envoie que la requête de recherche, sans votre conversation, votre contexte Moodle ni vos clés, et l’affiche sous la réponse. Lorsque du contexte Moodle est joint, vous approuvez d’abord chaque requête.
- L’assistant Mistral AI utilise désormais l’API Conversations de Mistral. Les conversations restent en mémoire sur votre Mac et ne sont pas conservées par Mistral.
- **Afflux de notifications.** Entre deux vérifications, MoodBuro lit désormais jusqu’à 100 nouvelles notifications Moodle au lieu des 20 plus récentes seulement.
- **Démarrage plus léger.** Les vues secondaires se chargent à la première ouverture, et les requêtes vers chaque site partagent un même ensemble de connexions. Les fenêtres étroites et l’interface en français sont mieux mises en page.

## Correctifs de la version 0.4.3

- Les liens Moodle de l’emploi du temps restent rattachés à leur séance. Certaines semaines, un lien apparaissait aussi, sans intitulé, sur toutes les autres séances du même module.
- Les intervenants annoncés par une ligne terminée par deux-points, comme « Modération : » ou « Table ronde : », apparaissent désormais avec le nom qui suit au lieu de former un intervenant à part.
- Les jeux de rôle qui consacrent une ligne à chaque rôle proposent désormais ces rôles dans **Votre groupe**. Choisissez le vôtre pour afficher la salle et les intervenants de ce rôle.

## Correctifs de la version 0.4.2

- Dans le menu de la barre des menus de macOS, des séparateurs isolent la prochaine séance de l’emploi du temps.
- Le panneau des prochaines séances s’ouvre sans faire scintiller la page Moodle.

## Nouveautés de la version 0.4.1

- **Cartes de séances sous le calendrier de la barre d’outils**. Le panneau s’ouvre sous le bouton et regroupe les prochaines séances par jour. Sélectionnez une carte pour ouvrir la séance dans Agenda › Emploi du temps.
- **Intitulé abrégé dans la barre des menus de macOS**. Sélectionnez la séance pour retrouver son intitulé complet, ses horaires et sa salle dans l’emploi du temps.
- **MoodBuro › Vérifier les mises à jour** lance une recherche manuelle. Si la recherche automatique est activée, MoodBuro affiche une notification macOS lorsqu’une version plus récente est détectée au lancement ou lors d’une recherche périodique.

## Nouveautés de la version 0.4.0

- **Les séances de l’emploi du temps dans Agenda › À venir** apparaissent avec les échéances et les évènements Moodle. Sélectionnez une séance pour ouvrir sa semaine enregistrée.
- **La prochaine séance dans la barre d’outils et le menu de la barre des menus** affiche le cours en cours ou à venir. Le menu de la barre d’outils présente jusqu’à quatre séances dans les sept prochains jours.
- **Ouvrir comme emploi du temps** est disponible pour les fichiers compatibles d’un cours avant leur enregistrement, ainsi que dans le lecteur PDF intégré pour les organisations prises en charge.

## Correctifs de la version 0.3.5

- Les ateliers qui réunissent deux sous-groupes, par exemple `Groupe 1A & 1B`, proposent un choix commun et affichent la salle et l’intervenant indiqués pour ce binôme.
- Quand l’atelier et le tronc commun en autonomie alternent sur deux créneaux, le choix du groupe d’atelier conserve le créneau d’autonomie attribué à votre groupe.

## Nouveautés de la version 0.3.4

- **Un seul choix de groupe pour les séances répétées** : quand plusieurs séances d’un même cours proposent les mêmes groupes dans la semaine, le panneau de la séance propose d’appliquer votre groupe aux autres (« Appliquer « Groupe 2 » aux 2 autres séances »). Les réponses déjà données ne sont jamais modifiées, et les ateliers en rotation du vendredi gardent leur choix commun.
- La lecture des emplois du temps suit InspCal 2.3 : dans les semaines lues ou modifiées désormais, les liens périmés vers les pages de ressources de l’ancien Moodle de l’ENA ne sont plus affichés parmi les intervenants. Les fichiers de biographie directs sont conservés. Réenregistrer une semaine antérieure peut indiquer une fois ces séances comme modifiées.
- **Ouvrir comme emploi du temps depuis les fichiers enregistrés d’un cours** : la copie enregistrée d’un PDF d’emploi du temps s’ouvre directement dans Agenda › Emploi du temps, comme depuis Téléchargements.

## Nouveautés de la version 0.3.2

- **L’assistant IA consulte votre emploi du temps** : posez des questions comme « Quels sont mes cours aujourd’hui, et où ? ». Il répond à partir des semaines enregistrées dans MoodBuro, avec les horaires de Paris, les salles et les intervenants. L’accès est en lecture seule, et l’assistant ne propose cette fonction que pour les organisations dotées d’emplois du temps InspCal, lorsque le contexte Moodle est joint.
- **Des cartes de séances dans les réponses** : chaque séance citée apparaît sous la réponse avec son jour, ses horaires et sa salle. Elle indique aussi si la séance est à distance ou provisoire, et ouvre la semaine dans Agenda › Emploi du temps.
- Lorsque le partage du contexte Moodle est activé, les séances consultées par l’assistant (intitulé, horaires, salle et intervenants) sont envoyées au fournisseur d’IA, comme le reste du contexte.
- Lecture des emplois du temps : prise en charge de la semaine du 16 au 20 novembre (en-têtes de demi-promotion, groupes sur plusieurs lignes, fin des votes).

## Correctifs de la version 0.3.1

- Les choix de participation restent lisibles dans les panneaux étroits, y compris en français.
- Le retour à l’agenda ne réutilise plus une demande de lecture déjà traitée, ce qui évite un message erroné indiquant que la page a changé.
- Les séances conservent leur identité après le choix d’un groupe : elles ne disparaissent plus à l’enregistrement et ne sont plus signalées à tort comme hors de votre semaine. Les exports ICS conservent aussi ces identités ; un enregistrement refuse désormais les identifiants en double au lieu d’écraser une séance.

Si une séance a disparu d’une semaine enregistrée avec la version 0.3.0, rouvrez ses choix et enregistrez-les à nouveau après la mise à jour pour la restaurer.

## Nouveautés de la version 0.3.0

- **Emplois du temps InspCal pour le Moodle de l’INSP** : ouvrez un PDF compatible depuis le menu contextuel Moodle ou les téléchargements, puis retrouvez les semaines enregistrées dans l’agenda, même hors connexion.
- **Vue hebdomadaire et liste des séances**, avec salles, intervenants, liens et choix de groupes ou de participation. Vérifiez les changements avant d’enregistrer une semaine corrigée.
- **Synchronisation avec Calendrier**, dans un calendrier « Emploi du temps » dédié, et export au format ICS. Les réglages InspCal permettent de choisir la cohorte, le préfixe des événements et les rappels exportés.

## Vos cours, dans une interface pensée pour le Mac

- **Plusieurs organisations Moodle**, chacune avec son accès, son abréviation personnalisable et, sur macOS 14 et versions ultérieures, son profil WebKit persistant distinct.
- **Une interface discrète**, avec de vrais contrôles de fenêtre, des menus natifs, une barre d’outils compacte et une fenêtre qui retrouve sa taille et sa position.
- **Français et anglais**, langue du système ou choix explicite, apparence automatique, claire ou sombre et prise en compte des préférences de contraste et de mouvement.
- **Ouverture rapide avec ⌘K**, pour retrouver cours, activités, organisations et vues locales au-dessus de la page en cours.

| Fonction | Ce que vous pouvez faire |
| --- | --- |
| Signets | Enregistrer une page Moodle avec ⌘D, personnaliser son nom et choisir parmi huit icônes. Cinq signets sont visibles dans la barre latérale ; les suivants sont accessibles dans un menu natif. |
| Notifications | Consulter la boîte de réception, gérer les notifications lues et retrouver les compteurs dans la barre latérale, le Dock et la barre des menus. |
| Cours et agenda | Retrouver les cours, leurs activités et les échéances, épingler des cours et exporter l’agenda au format ICS. |
| Rappels | Activer les rappels locaux par organisation ou choisir un rappel pour une échéance. Ils sont désactivés par défaut. |
| Téléchargements | Suivre les transferts, retrouver l’historique, ouvrir les fichiers ou les afficher dans le Finder, avec un classement par organisation et par cours lorsque celui-ci est identifié. |
| Fichiers hors connexion | Sélectionner des fichiers de cours à conserver sur le Mac et les actualiser manuellement, en préservant les modifications locales et les versions précédentes. |
| Lecture de documents | Consulter les PDF et documents Office pris en charge dans des fenêtres de lecture natives. |
| Assistant IA facultatif | Utiliser Albert API ou Mistral AI avec votre propre clé, joindre explicitement un contexte Moodle, consulter les sources et confirmer les actions proposées. Avec Mistral AI, rechercher aussi sur le Web public si vous le souhaitez. |

L’assistant peut notamment retrouver des cours, activités, notifications, fichiers et échéances, ainsi que les séances des semaines d’emploi du temps enregistrées. Les actions qui modifient des données ou enregistrent un fichier demandent une confirmation. Lorsque la recherche Web est activée, chaque requête apparaît sous la réponse ; elle est confirmée au préalable si du contexte Moodle est joint. Les conversations restent en mémoire jusqu’à la fermeture de l’application.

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

## Identifiants et données locales

MoodBuro ne dessine pas de formulaire de mot de passe Moodle. Les jetons et clés d’API restent côté Rust et dans le trousseau du système ; ils ne sont pas stockés dans SQLite ni transmis à l’interface locale. Sur macOS, ils partagent un élément du trousseau et une lecture au démarrage. La première migration peut encore demander une autorisation pour chaque ancien élément.

Les pages Moodle et les fenêtres de connexion n’ont aucun accès aux commandes privilégiées de l’application. Les téléchargements sont limités à l’origine HTTPS autorisée. Les signets sont locaux et liés à leur compte ; le retrait ou le remplacement du compte les supprime.

Le retrait d’une organisation efface ses identifiants et métadonnées et demande la suppression de son profil isolé. Les fichiers téléchargés sont conservés. L’effacement WebKit est asynchrone ; certaines données et sessions SSO partagées peuvent subsister sur les anciennes versions de macOS.

## Développer et vérifier

Installez Node.js 22+, pnpm 9.15.9, Rust et les outils Xcode. Le compilateur Rust est fixé dans `rust-toolchain.toml`.

```sh
git clone https://github.com/kilianvivien/MoodBuro.git
cd MoodBuro
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm dev` lance seulement l’interface web. La connexion Moodle et le stockage sécurisé nécessitent Tauri. Le mode de démonstration `http://127.0.0.1:1420/?mac&demo` utilise des données fictives en mémoire, sans connexion réelle.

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

La version 0.1.0 a passé **109 tests d’interface et 112 tests Rust**, ainsi que les vérifications de format, de compilation, Clippy et de permissions IPC. Les tests automatisés et les contrats HTTP simulés ne remplacent pas la qualification sur des comptes et environnements réels.

Sur GitHub, le workflow CI se lance automatiquement pour les pull requests. Après un commit intégré directement à une branche, vous pouvez le lancer depuis l’onglet Actions.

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
docs/               Plans, décisions, guides et état d’implémentation
```

## Compatibilité et suite du projet

La distribution actuelle cible macOS. La qualification complète des versions de macOS, de l’exécution sur Intel, des fournisseurs SSO, des notifications natives et de l’accessibilité reste ouverte, de même que la qualification des mises à jour installées. La signature Developer ID et la notarisation ne sont pas prévues. Windows et Linux sont des cibles ultérieures.

Le lecteur PDF utilise un rappel privé de WebKit pour l’enregistrement ; sa compatibilité doit être vérifiée sur les versions de macOS prises en charge. MoodBuro est générique : aucune organisation n’est préconfigurée. Le projet est indépendant de Moodle HQ.


## Licence

[MIT](LICENSE) — © 2026 Kilian Vivien.

## Mises à jour

Les versions macOS sont compilées et signées sur le Mac avec `scripts/release.sh`. Après avoir poussé le tag, ajoutez les fichiers à un brouillon GitHub avec `scripts/release.sh --upload`, puis publiez la version avec `scripts/release.sh --publish`. GitHub Releases héberge toujours le manifeste `latest.json` et les archives universelles signées. Les tags `-beta.N` conservent un flux distinct. Voir les [consignes de publication](README.en.md#update-releases-maintainers).

Réglages → Général permet la recherche automatique au lancement puis toutes les six heures, sa désactivation, la consultation des notes, le suivi du téléchargement, l’installation et le relancement explicites.
