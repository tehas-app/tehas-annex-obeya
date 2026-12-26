# Opening somebody's older chats

Since v2.1.0 a person's chats belong to their account at the code host, not to their login. Chats from before open by themselves in most cases. Where Obeya can't tell whose they are they stay shut, and nothing of them is deleted. You can open them for the person they belong to.

Do it only when you know who the person is. A login is no proof: a login that somebody gave up can be taken by somebody else, who would then read the chats of the first.

**Update industry to v2.3.0 or later first.** An older one doesn't tell Obeya the number of an account. Chats that you open for a number stay shut beside it, also for their owner, until industry is updated.

The steps use this short form. Paste it once in the shell that you work in:

```
older() { sudo incus exec obeya -- runuser -u obeya -- /usr/local/bin/tehas-obeya older "$@" --state /var/lib/tehas-obeya; }
```

What it shows names people. Don't write it into a file or a ticket.

## Where all factories have public repositories, or a login has changed hands

These two need the chats opened right after the update and **before anybody signs in**:

- **All factories have public repositories.** No older chats open by themselves there. Do it for everybody.
- **A login has changed hands since people began to use Obeya.** Its older chats would open for whoever has it now, if they may read one of the private factories that the chats are about. No setting keeps them shut. Only when they belong to the right person's account are they shut for everybody else. Do it for these logins; all others open by themselves. The right person need not be there, and may have left: the number of their account is enough (step 3). If you can't find the number, don't let that login sign in to Obeya, and write to us first.

  If whoever has the login now has used Obeya under it already, the chats of both are in one file. Opening it gives them all to one, and the other loses theirs. Compare the last line in the list with the day on which the login changed hands: if it is later, don't open it by hand, and write to us before that login signs in. In v2.0.0 whoever has the login sees both already.

Ask everybody whose chats you will open before you update, by step 2, and note what step 3 shows, as nobody can work in the workshop while you do it. Tell those whom you can't reach in time to begin nothing in Obeya until theirs are open. One empty chat, a command or a followed ticket is enough, and their older chats can't be opened any more.

Update industry first. Then set `[annex.obeya.release] tag = "v2.1.0"` in industry's settings repository and merge it. People can't open Obeya from the moment that the host has fetched it, until you are done. Have the host fetch it now, as it does so every five minutes only, and until then the command below would start the version of before:

```
sudo systemctl start industry-pull.service
sudo -u industry git -C /var/lib/industry/settings grep -h -A3 -F -e '[annex.obeya.release]' -- '*industry.toml'
```

It must show `tag = "v2.1.0"`. If it shows another tag or an error, don't go on.

Then stop the workshop before you update Obeya, which signs people out and ends the work of its agents:

```
sudo incus exec workshop -- systemctl stop industry-workshop
sudo industry annex apply obeya
```

The second command says `Obeya v2.1.0 fits this industry`. If it names another version, stop there. Then it says that the workshop could not be asked, and fails. That is right here. It may also say that Obeya doesn't answer, as the first start can take long. If it says anything else, stop and look. Until both run again, don't start the machine anew and run no other industry command, as that can start the workshop.

Wait until Obeya answers, with the block in [When a start takes long](going-back.md#when-a-start-takes-long), and don't run the command a second time here. Then go through the steps below. The person need not have signed in: their first sign-in opens the chats, whatever their login is by then.

At the end start the workshop, in place of step 7. The second command starts Obeya and must end with 0. If it says that Obeya doesn't answer, see the same section:

```
sudo incus exec workshop -- systemctl start industry-workshop
sudo industry annex apply obeya
```

## The steps

1. Stop Obeya, as the command refuses while it runs, and list the chats that have not opened:

   ```
   sudo incus exec obeya -- systemctl stop tehas-obeya
   older show
   ```

   It shows the login, how many chats, from when to when, and why they are shut. It shows no title and no text, and changes nothing. If it asks for one start of Obeya first, start it with `sudo incus exec obeya -- systemctl start tehas-obeya`, wait until it answers, and begin this step again.

2. Begin with the person whom you yourself know to have had this login then, not with whoever asks for the chats. If only they say that it was theirs, don't open them.

   Ask the person, by a way that doesn't go through that login: in the room, by phone, or in a chat where you know them already. Ask which login they had when they wrote the chats, roughly from when to when, and what they were working on in that time or with whom. **Don't tell them what the list says; let them tell you.** Compare the times with the list. It shows no title, so weigh the rest by what you know yourself. If something doesn't fit, or you are in doubt, stop here. If you have to wait for an answer, start Obeya meanwhile, and begin at step 1 again.

3. Look up their account at the code host. On GitHub, with the login that they have now:

   ```
   gh api users/THEIR-LOGIN-NOW --jq '"\(.login): --host github.com --account \(.id) --made \(.created_at)"'
   ```

   An account that was made after the first of these chats can't be the one that wrote them.

   If you can't ask for their login, take a ticket of that time that you know to be theirs. It should show the number of the account that wrote it, also if the login is another one now. A ticket by `ghost`, or by a login that ends in `[bot]`, gives no person's number. The second line then shows the three words for that number:

   ```
   gh api repos/OWNER/REPO/issues/TICKET --jq '.user | "\(.login) \(.id)"'
   gh api user/NUMBER --jq '"\(.login): --host github.com --account \(.id) --made \(.created_at)"'
   ```

4. Keep a copy of everything, once for all the people that you do now. An opening can't be taken back without it. Look first that `/root` has room for it:

   ```
   sudo incus exec obeya -- du -sh /var/lib/tehas-obeya
   sudo df -h /root
   ```

   ```
   sudo mkdir -m 700 /root/obeya-before-opening &&
     sudo sh -c 'incus exec obeya -- tar -cf - --numeric-owner -C /var/lib/tehas-obeya . | tar -xpf - --numeric-owner -C /root/obeya-before-opening'
   ```

   If it says that the folder is there already, it holds a copy from before. Once Obeya has run since then, that copy is no way back: delete it, as in step 8, and make a new one.

   Then see that the copy is whole. Both lines must be the same:

   ```
   sudo incus exec obeya -- sh -c 'cd /var/lib/tehas-obeya && find . -type f -exec sha256sum {} + | sort | sha256sum'
   sudo sh -c 'cd /root/obeya-before-opening && find . -type f -exec sha256sum {} + | sort | sha256sum'
   ```

   It holds everybody's chats. Leave it on this machine, where only root can read it.

5. Look at what would be done, with the words from step 3. This changes nothing yet:

   ```
   older open THEIR-OLD-LOGIN --host github.com --account NUMBER --made WHEN
   ```

   Compare the login, the host and the number with step 3, letter by letter. A wrong number gives the chats to somebody else, and a wrong host to nobody. That Obeya has never met the account is right for somebody who hasn't signed in since the update. If it says that Obeya knows no account at the host, only at another, look at the host again.

   **Stop if it says one of these, and ask again by step 2:** `Obeya first met the account … under another login`, or that another account, or others, were `first met under the login` whose chats these are. The chats may be somebody else's then.

   With the first, look at the login under which the account was last here. **If it is the very login of these chats, the account came to that login later: don't open.** If it is another one, it may be somebody who had already changed their login before they signed in to v2.1.0. If they told you of that change themselves, and all the rest fits, go on.

   With the second, go on only when you know why another account had this login, and that the chats are older than that.

   If it says that somebody else may have written in the file meanwhile, write to us before you go on.

   If it refuses, nothing was changed, and it says why. If it says that the account has chats of its own already, both stay as they are: write to us.

6. Run the same again with `--yes` at the end. It must say `Opened.` Read what it says before that once more. If it differs from step 5, go to "If you opened them for the wrong account". If it says that it did not come to its end, run the same once more before you start Obeya. The second run may say `These chats belong to this account already` instead: then it is done. While the command with `--yes` stands still, Obeya does not start.

   Then look at the end of the list, under "Opened by hand":

   ```
   older show
   ```

   If something in it is wrong, go to "If you opened them for the wrong account" now, before you start Obeya. Otherwise go on with the next person at step 2.

7. Start Obeya, and ask the person to sign in and look:

   ```
   sudo incus exec obeya -- systemctl start tehas-obeya
   ```

   The log says on which day a file was opened by hand, and not whose. `older show` has the login and the account. If you go back to v2.0.0 later and update again, it no longer lists what you opened before, but the chats still belong to the same account.

8. When everybody has their chats, delete the copy. What people remove from now on is still in it:

   ```
   sudo rm -r /root/obeya-before-opening
   ```

## If you opened them for the wrong account

This works as long as Obeya has not been started since step 4. It takes back everything that you opened since then. If Obeya has run, stop it and write to us: the copy would take from everybody what they wrote since.

1. Set the folder's content aside, and put the copy in its place:

   ```
   sudo incus exec obeya -- mkdir -m 700 /var/lib/obeya-set-aside
   sudo incus exec obeya -- find /var/lib/tehas-obeya -mindepth 1 -maxdepth 1 -exec mv -t /var/lib/obeya-set-aside {} +
   sudo sh -c 'tar -cf - --numeric-owner -C /root/obeya-before-opening . | incus exec obeya -- tar -xpf - --numeric-owner -C /var/lib/tehas-obeya'
   ```

2. Run the two lines of step 4 that compare. They must be the same.

3. Only then delete what you set aside, and go on at step 5:

   ```
   sudo incus exec obeya -- rm -r /var/lib/obeya-set-aside
   ```
