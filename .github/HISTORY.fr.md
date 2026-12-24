# Historique de MoodBuro · 0.3.0 – 0.6.1

[Retour à la présentation](../README.md)

## Correctifs de la version 0.6.1

- Les emplois du temps utilisent le lecteur d’InspCal 3.0 : une date ou un horaire illisible n’empêche plus d’ouvrir toute la semaine, et les groupes aux noms nouveaux sont mieux reconnus.
- Les séances incertaines portent la mention « À vérifier », avec la ligne imprimée dans le PDF. Un horaire illisible n’apparaît plus comme une journée entière et peut être complété.
- Les lignes, pages et colonnes que MoodBuro n’a pas bien comprises sont listées sous la semaine.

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
