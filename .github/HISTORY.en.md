# MoodBuro release history · 0.3.0 – 0.6.1

[Back to the README](../README.en.md)

## Fixes in 0.6.1

- Timetables use the InspCal 3.0 reader: one unreadable date or time no longer stops the whole week from opening, and groups with new names are recognised more often.
- Sessions MoodBuro is unsure of are marked “To check”, with the row printed in the PDF. Unreadable hours are no longer shown as an all-day session, and you can fill them in.
- Rows, pages and columns MoodBuro did not understand are listed under the week.

## New in 0.6.0

- Follow downloads in the toolbar and Moodle popups, retry cancelled transfers and recover interrupted saves.
- Open courses from the Dock, find cached titles in Spotlight and prepare a draft from Finder’s Services menu.
- Choose optional download archiving in Settings → Files. When removing an organisation, you can archive downloads and offline files separately and export download history.
- Open or mark notifications as read from macOS, and export a redacted diagnostic report from Help.

## Fixes in 0.5.3

- Web search in the AI Assistant now works when Mistral 5 Flash or Mistral 5 Nano is the selected model. These models can’t search the web themselves, so MoodBuro runs the search with Mistral Small instead. As before, only the search query is sent.
- When a model can’t run web search, the answer now says so and suggests choosing another Mistral model in Settings, instead of reporting that web search is unavailable.

## Fixes in 0.5.1

- Timetable imports now offer a single group choice when an activity lists a separate session for each group. Choosing a group keeps its session in your agenda. Leaving the choice unanswered keeps every session.
- Negotiation simulations that list roles on separate rows now offer those roles as group choices, with the room and coaches for each role.

## What’s new in 0.5.0

- **Optional web search with Mistral AI.** Turn on **Search the web** in Settings › AI Assistant to let answers cite public web pages. MoodBuro sends only the search query, without your conversation, Moodle context or keys, and shows it under the answer. When Moodle context is attached, you approve each query first.
- The Mistral AI assistant now uses Mistral’s Conversations API. Conversations still stay in memory on your Mac and are not stored by Mistral.
- **Notification bursts.** MoodBuro now reads up to 100 new Moodle notifications between two checks instead of only the latest 20.
- **Lighter startup.** Secondary views load on first use, and requests to each site share one connection pool. Narrow windows and the French interface are tidier.

## Fixes in 0.4.3

- Moodle links in the timetable stay with their own session. In some weeks, a link could also appear, without a label, on every other session of the same module.
- Speaker lines that end with a colon, such as “Modération :” or “Table ronde :”, now appear with the name that follows instead of as a separate speaker.
- Role-play sessions that list each role on its own row now offer those roles under **Your group**. Choose yours to see the room and speakers for that role.

## Fixes in 0.4.2

- Separators set the next timetable session apart in the macOS menu bar.
- The upcoming sessions panel opens smoothly over the Moodle page.

## What’s new in 0.4.1

- **Session cards under the toolbar calendar**. The panel opens directly below the button and groups upcoming sessions by day. Select a card to open that session in Agenda › Timetable.
- **Shorter session titles in the macOS menu bar**. Select a session to see its full title, time and room in the timetable.
- **MoodBuro › Check for Updates** starts a manual check. With automatic checks enabled, MoodBuro sends a macOS notification when it finds a newer version at launch or during a scheduled check.

## What’s new in 0.4.0

- **Timetable sessions in Agenda › Upcoming** appear alongside Moodle deadlines and events. Select a session to open its saved week.
- **Next session in the window toolbar and menu bar icon** shows the current or next class. The toolbar menu lists up to four sessions over the next seven days.
- **Open as Timetable** is available on eligible course files before they’re saved and in the native PDF reader on supported sites.

## Fixes in 0.3.5

- Workshops with paired subgroups, such as `Groupe 1A & 1B`, offer one choice per pair and show the room and instructor printed for that pair.
- When a workshop and independent study run in complementary time slots, choosing your workshop group keeps the independent-study slot assigned to that group.

## What’s new in 0.3.4

- **One group choice for repeated sessions**: when several sessions of the same course offer the same groups in a week, the session panel offers to apply your group to the others (“Apply “Groupe 2” to the 2 Other Sessions”). Answers you already gave are never changed, and Friday rotation workshops keep their single shared choice.
- Timetable reading follows InspCal 2.3: in weeks read or edited from now on, outdated links to the former ENA Moodle’s resource pages are no longer listed under speakers. Direct biography files are kept. Saving an earlier week again may show those sessions as changed once.
- **Open as Timetable on saved course files**: a saved copy of a timetable PDF in a course’s files opens straight into Agenda › Timetable, as in Downloads.

## What’s new in 0.3.2

- **The AI assistant reads your timetable**: ask questions such as “What are my classes today, and where?”. It answers from the weeks saved in MoodBuro, with Paris times, rooms and speakers. Access is read-only, and the assistant only offers it for organisations with InspCal timetables when Moodle context is attached.
- **Session cards in answers**: each cited session appears under the answer with its day, times, room, and whether it is remote or tentative. Choosing a card opens that week in Agenda › Timetable.
- With Moodle context sharing on, the sessions the assistant looks up (title, times, room and speakers) are sent to the AI provider along with the rest of the context.
- Timetable reading: support for the 16–20 November week (half-cohort headings, groups that wrap across lines, the vote end-time rule).

## Fixes in 0.3.1

- Participation choices remain readable in narrow panels, including French labels.
- Returning to Agenda no longer replays an already handled timetable request, avoiding a misleading “page changed” error.
- Sessions keep their identities after a group choice, preventing disappearing events when saving and incorrect “outside your week” entries. ICS exports preserve those identities too; saves now reject duplicate IDs instead of overwriting a session.

If a session disappeared from a week saved with 0.3.0, reopen its choices and save them again after updating to restore it.

## What’s new in 0.3.0

- **InspCal timetables for INSP’s Moodle**: open a supported PDF from the Moodle context menu or Downloads, then find saved weeks in Agenda, even offline.
- **Week and list views**, with rooms, speakers, links and group or attendance choices. Review changes before saving a corrected week.
- **Calendar sync** to a dedicated “Emploi du temps” calendar, plus ICS export. InspCal settings let you choose the cohort, event prefix and exported reminders.
