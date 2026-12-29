# Changelog

Obeya's changes, one section per release, newest first. Obeya kept no changelog before 2.0.0; the notes of its earlier releases are on the repository's [releases page](https://github.com/tehas-app/tehas-annex-obeya/releases).

## v2.2.0

You can write a comment on a ticket without opening a chat, and the room opens at its beginning. Refine is gone, as it leaves the factory and industry in their 2.4. It runs beside the same industry as v2.1.0.

### For whoever runs Obeya

- **From v2.1.0 or v2.1.1** the update changes no file on the machine. You can go back by setting the tag you had and taking the same steps.
- **From v2.0.0** this is the update to v2.1.0 as well: the first start changes `obeya.db` and keeps a safety copy for 30 days, older chats open by the rules of v2.1.0, and going back takes more than setting the tag. Read [For whoever runs Obeya](https://github.com/tehas-app/tehas-annex-obeya/releases/tag/v2.1.0) of v2.1.0 before you begin. Where it or a page that it names says `v2.1.0` for the tag to set, write `v2.2.0`.
- Each package holds the licence texts of what is in it, under `plugin/room/dist/licences/`.

### Changes

- **Write a comment on a ticket from its view.** It is posted on the ticket as yours, with no chat. Where the ticket waits for a person, the same place is offered as the answer, and it says what a comment does there and what it does not. While the factory works on a ticket no comment is taken, and the place says so.
- **A comment whose answer is lost is not posted twice** while the page is open: the room looks at the ticket before it sends again, and your words stay until they are posted. After a reload it no longer knows of the comment, so look at the ticket before you write it again.
- **The room opens at its beginning,** and no longer with "This chat is not here." in its middle. An industry whose page names a place can open it at one ticket or at the milestones.
- **Refine is no longer offered,** by the room or by the helper. Ask for a blueprint, or change the ticket's text. A chat from before still opens; its Refine button is closed and says why. This is so beside an earlier industry too, which still has the press.
- Over a list, the link of a ticket that cannot be read leads to that ticket when you copy it. Inside industry's page it led to the front of the site.

### Known issues

- Those of v2.1.0 stand, but for the two buttons that v2.1.1 took out and the page at which the room opens.
- When you load the whole page again, the room is back at the place where it opened, and not where you were.
- Of a comment over 2000 characters the room can read only the beginning. If its answer is lost and one that begins alike is on the ticket, it asks you to look yourself.
- If you send the same comment from a second tab or on GitHub while the room still shows an older view of the ticket, the room can say that yours is posted when it wasn't sent. Look at the ticket.

### Adopter action

- From v2.0.0, first do what v2.1.0 asks before its update.
- Set `[annex.obeya.release] tag = "v2.2.0"` in industry's settings repository and merge it. Have the host fetch it now with `sudo systemctl start industry-pull.service`, as it does so every five minutes only. Then run `sudo industry annex apply obeya`. It must say `Obeya v2.2.0 fits this industry`: if it names another version, the new tag has not arrived, so fetch it and run the command again.
- Reload the room in the browser and open a ticket. It worked when a place to write stands under its comments: "Write a comment", or "Answer …" where the ticket waits for a person.

## v2.1.1 (2026-12-29)

A page of the room no longer hangs on a text with an empty heading, and two buttons that did nothing are gone. It runs beside the same industry as v2.1.0.

### For whoever runs Obeya

- **From v2.1.0** the update changes no file on the machine. You can go back to v2.1.0 by setting its tag again and taking the same steps.
- **From v2.0.0** this is the update to v2.1.0 as well: the first start changes `obeya.db` and keeps a safety copy for 30 days, older chats open by the rules of v2.1.0, and going back takes more than setting the tag. Read [For whoever runs Obeya](https://github.com/tehas-app/tehas-annex-obeya/releases/tag/v2.1.0) of v2.1.0 before you begin. Where it or a page that it names says `v2.1.0` for the tag to set, write `v2.1.1`.

### Changes

- **A text with an empty heading no longer hangs the page.** A line with only a heading's mark and a space, such as `## `, made the browser's page of the room stop answering, in a ticket's text, a comment, a release's notes or a chat. Such a line is shown as it was written now. It was so since v2.0.0, so update if people write on your tickets whom you don't know.
- "Sign out" in the menu under your account and "Rooms" at the foot of the list are gone, as neither did anything. Sign out on the workshop's own page.

### Known issues

- Those of v2.1.0 stand, but for the two buttons. The room still opens with "This chat is not here." in its middle: press **New chat**, and it is at its beginning.

### Adopter action

- From v2.0.0, first do what v2.1.0 asks before its update.
- Set `[annex.obeya.release] tag = "v2.1.1"` in industry's settings repository and merge it. Have the host fetch it now with `sudo systemctl start industry-pull.service`, as it does so every five minutes only. Then run `sudo industry annex apply obeya`. It must say `Obeya v2.1.1 fits this industry`: if it names another version, the new tag has not arrived, so fetch it and run the command again.
- Reload the room in the browser and open the menu under your account. It worked when "Sign out" is no longer in it.

## v2.1.0 (2026-12-28)

Your chats are kept by your account, a removal reaches the safety copy too, and the room says more plainly what happened. It runs beside the same industry as v2.0.0. Chats are kept by account only beside industry v2.3.0 or later, which names it; beside an earlier one they open by login, as in v2.0.0.

### For whoever runs Obeya

- **The first start changes the shared file, `obeya.db`.** It keeps a safety copy of it first, beside it and for 30 days, and the log names the day on which the copy goes. That day goes by the machine's clock, so see that it is right before you update. Leave room on the disk for a second `obeya.db`.
- **The first start can take a minute or more,** with some thousand people or an `obeya.db` of some hundred MB. `industry annex apply` may then give up and say that it failed. Obeya goes on starting, and people can open it as soon as it answers. Don't run the command again meanwhile, as that starts Obeya anew: [When a start takes long](docs/going-back.md#when-a-start-takes-long). Beside an industry before v2.3.0, wait until it answers and then run the command once more: only then can people open it. Where every start takes longer than the command waits, update industry first. To see before the update how large yours is: `sudo incus exec obeya -- sh -c 'cd /var/lib/tehas-obeya && du -h obeya.db && ls people | grep -c "\.db$"'` shows the size of the file and the number of people.
- **Update industry first, to v2.3.0 or later, and then Obeya, on one day if you can.** The way back is then still open when the change begins to work.
- **Where all your factories have public repositories, read [Opening somebody's older chats](docs/opening-older-chats.md) before you update.** No older chats open by themselves there. You open them before anybody signs in, as somebody's can't be opened any more once they have begun something new.
- **Before the update, look whether a login has changed hands since people began to use Obeya.** Within the 30 days the older chats of a login open for whoever has it now, if they may read one of the private factories that the chats, the commands or the tickets of that login are about, also if somebody else wrote them. If one has, open those chats for the right person before anybody signs in: [Opening somebody's older chats](docs/opening-older-chats.md).
- **Everywhere else, have everybody sign in once, soon after both are updated, with the login they had before.** Older chats then open by themselves if their owner signs in within 30 days, and if at least one of them is about a factory with a private repository that the owner may read. The days begin with the first sign-in after both updates. Chats that don't open are not deleted, and you can open them for the person they belong to, as long as that person has begun nothing new. Tell whoever misses theirs to begin nothing until they are open: [Opening somebody's older chats](docs/opening-older-chats.md).
- **Going back to v2.0.0 takes more than setting the tag back,** as v2.0.0 does not start on the changed file. It is possible until the safety copy goes, 30 days after the first start, also if industry is updated later than Obeya. In v2.0.0 only those have their older chats for whose account v2.1.0 had opened them, at a sign-in or by hand, and who still have the login that those were kept under. A sign-in beside an industry before v2.3.0 opens them for no account. Everybody else's are set aside until you update again. Shared commands and followed tickets are then as they were on the day of the update, without what was removed since. The way back needs `sqlite3` and `gh` on the host. Read [Going back to v2.0.0](docs/going-back.md) before you do it.

### Changes

- Beside industry v2.3.0 or later, your chats, drafts, commands and files are kept by your account at the code host, and stay yours when your login changes.
- What you remove goes from the safety copy too. Where something may still be in it, the answer says so, with the day on which the copy goes if that is still to come.
- `POST /api/history/clear` clears your history in every factory that you may read as you clear it. Its answer says with `left` whether something stayed. When nothing may go and industry does not answer, nothing is removed and it says to try again. The room's own menu clears the open factory.
- While you are signed out, or after 12 hours without using Obeya, a chat gets no news of its ticket. Open the ticket to see where it stands. A line you kept for later is answered when you open that chat after the ticket's work has ended.
- Inside industry's page a chat message, and every other form of the room, can be sent.
- A long chat scrolls inside its own frame and opens at its newest line, and the message box stays at the foot. Read back in it, and you stay there while an answer comes, until you write. In a very low window, as on a phone held sideways, scroll the frame down to the message box.
- On a phone held upright you can write: the list of chats is a drawer there, opened by the button at the top left, and the top bar fits the screen. Any page up to 900 pixels wide has the drawer, as on most tablets held upright, and its button shows how many things need you.
- A refused press says why. A move or a press that a helper offered in a chat, once refused, is answered with the reason, and the chat keeps a line with it.
- A message is shown over the open board or sheet, and its button can be pressed there. One that tells of the safety copy stays until you close it.
- The bell of a reminder has its right size, and two buttons that did nothing are hidden.
- New for whoever runs Obeya: `tehas-obeya older` lists the older chats that have not opened, without their titles or text, and opens somebody's for their account.
- New in the answers: `notice`, a sentence for the person, in the state and in the answers to a removal; and `left`, as above.

### Known issues

- The room opens with "This chat is not here." in its middle. Press **New chat**, and it is at its beginning. It is the same in v2.0.0.
- Those of v2.0.0 stand.
- Older chats can't be opened for somebody who has begun something new since the update, be it an empty chat, a command or a followed ticket, as the two can't be joined yet. Both stay as they are.
- A refused change to a ticket's text that a helper offered shows its reason, and the chat keeps no line of it.
- At the side the list you haven't chosen shows too, so Chats and Tickets stand one below the other. Only the one you chose can be pressed. It is the same in v2.0.0.
- On a phone the names of a ticket's steps lie over each other in its sheet.
- At the end of a chat, opening a fold in its last card, such as What and Done when, goes to the card's foot. Scroll up to what you opened. This is new since v2.0.0.
- A press under More actions can go unheard while the row of actions is drawn anew. Press it again. It is the same in v2.0.0.
- A chat that is open while you clear your history stays on the screen until you open another.
- "Sign out" in the menu under your account does nothing, and you stay signed in. Sign out on the workshop's own page instead. "Rooms" does nothing either. It is the same in v2.0.0.

### Adopter action

- Where all your factories have public repositories, or a login has changed hands, don't do the next step yet: follow [Opening somebody's older chats](docs/opening-older-chats.md), which has the update in it.
- Everywhere else, set `[annex.obeya.release] tag = "v2.1.0"` in industry's settings repository and merge it. Have the host fetch it now with `sudo systemctl start industry-pull.service`, as it does so every five minutes only. Then run `sudo industry annex apply obeya`. It must say `Obeya v2.1.0 fits this industry`: if it names another version, the new tag has not arrived, so fetch it and run the command again. Then have everybody sign in once, as above.

## v2.0.0 (2026-12-16)

Obeya 2.0 is Obeya as an annex of industry: it runs behind industry's annex door, ships no pages of its own, and its room is a plugin that travels inside each program tarball and that industry's shell frames.

**Obeya v2.0.0 needs industry 2.1.1 or later for the room.** It needs industry's `obeya` API at 2.1, which industry serves from 2.1.1. Industry v2.1.0 serves `obeya` 2.0, so it refuses this release before anything changes.

### Changes

What 2.0.0 changes from the fourth release candidate:

- The room works inside industry's shell through its relay. The room takes its scope from its host and calls Obeya through the host's relay, and the page holds no credential. Obeya takes a relayed call through its door with the annex key and the person's session, reaches only a factory's routes for that person, and answers a call from a view framed as a version it does not serve with `x-industry-relay: reload`, so the view loads again as the version industry serves now (tehas-app/tehas-annex-obeya#664; industry's relay is tehas-app/tehas-industry#2586).
- Obeya needs industry's `obeya` API at 2.1, the version that adds the relay's two headers, `x-industry-framed` and `x-industry-relay`. `tehas-obeya requires --json`, and the signed requires file of the release, now say `{"requires":1,"apis":{"gateway":"2.0","obeya":"2.1"},"serves":{}}`.
- A release candidate and a final run the Kani proofs on the forges, split in two, one release at a time (tehas-app/tehas-annex-obeya#660).

### Known issues

- The room view's UI oracle stays disabled for this release: it runs and reports, and it never fails a gate. Enforcement comes in a later release (tehas-app/tehas-annex-obeya#620).
- Behaviours designed in the room's prototype and not yet built on the room view are listed in tehas-app/tehas-annex-obeya#622. None is a regression of something that worked before.
- The room does not yet follow its live stream: after a write the side does not read the tickets again, and the chat on screen does not follow the stream's news of it. A page reload shows the current state (tehas-app/tehas-annex-obeya#655, of the defects listed in tehas-app/tehas-annex-obeya#624).

### Adopter action

- Upgrade industry to 2.1.1 or later first: an earlier industry refuses this release.
- Then set `[annex.obeya.release] tag = "v2.0.0"` in industry's settings repository and run `sudo industry annex apply obeya`.
