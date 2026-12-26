# Going back to v2.0.0

v2.0.0 finds a person's chats by their login. v2.1.0 finds them by their account, once industry names it, so somebody who changes their login keeps them. Its first start changes `obeya.db` for that, and v2.0.0 doesn't start on the changed file. It keeps the file of before beside it, `obeya.db.before-2`, for 30 days. The log names the last day. If it does not, because the machine went down during that first start, count 29 days from the day of the update, to be on the safe side. The day goes by the clock of the machine that Obeya runs on. If that clock is ahead, even for a moment, the file of before goes too early, so see that it is right before you update. After that day there is no way back.

What people did in v2.1.0 with their own chats stays. What they shared with others, and the tickets they follow, are as they were on the day of the update. People who first came in v2.1.0, or whose older chats didn't open there, don't see in v2.0.0 what they wrote in v2.1.0. It is back after you update again. What they write in v2.0.0 meanwhile doesn't open by itself then.

Not everybody has their older chats in v2.0.0. Only those have them whose account is known and still has the login that their chats were kept under. Everybody else's are set aside, so that nobody else finds them: those of people who changed their login, also if you opened them by hand, and of all who haven't signed in since the update. They come back when you update again. Tell people before you begin.

The commands are for a host of tehas-industry, where Obeya's files are in its container under `/var/lib/tehas-obeya`. Run them in this order, and stop at the first one that fails. The host needs `sqlite3`, and `gh`, signed in as anybody.

If you have gone back before, nothing of that time may be left. This must print nothing. If it does print something, see "The copies you made" first:

```
sudo find /root -maxdepth 1 -name 'obeya-*'
sudo incus exec obeya -- find /var/lib -maxdepth 1 -name 'tehas-obeya-*'
```

## When a start takes long

This is written for industry v2.3.0 or later. Beside an earlier industry, wait until Obeya answers and then run the command once more: only then can people open it. Step 3 of "Updating again" is the exception, as Obeya is stopped there on purpose. Where every start takes longer than the command waits, update industry first.

`industry annex apply` may give up waiting for Obeya, and then says that it failed. Obeya goes on starting all the same, and people can open it as soon as it answers. With some thousand people, or with an `obeya.db` of some hundred MB, a start can take a minute or more, and the first one of v2.1.0 the longest. Don't run the command again meanwhile, as that starts Obeya anew. Wait until this ends:

```
while :; do
  if sudo incus exec obeya -- ss -ltnp </dev/null | grep -q '"tehas-obeya"'; then echo "Obeya answers"; break; fi
  is=$(sudo incus exec obeya -- systemctl is-active tehas-obeya </dev/null || true)
  if [ "$is" != active ]; then echo "OBEYA DOES NOT RUN: $is"; break; fi
  sleep 5
done
```

It has to say `Obeya answers`. If it shows an error about `ss` instead, the container has no such program: stop it with Ctrl-C and write to us. If it says `OBEYA DOES NOT RUN`, read the log, as in step 7 of "Updating again". Once Obeya answers, the start is done, and the command isn't needed again.

With some thousand people every start can take longer than the command waits, with v2.0.0 too. Then the command says each time that it failed. What counts there is that Obeya answers.

## Going back

1. Stop Obeya:

   ```
   sudo incus exec obeya -- systemctl stop tehas-obeya
   ```

2. Keep a copy of everything. Look first that `/root` has room for it:

   ```
   sudo incus exec obeya -- du -sh /var/lib/tehas-obeya
   sudo df -h /root
   ```

   ```
   sudo mkdir -m 700 /root/obeya-before-going-back
   sudo sh -c 'incus exec obeya -- tar -cf - --numeric-owner -C /var/lib/tehas-obeya . | tar -xpf - --numeric-owner -C /root/obeya-before-going-back'
   sudo ls /root/obeya-before-going-back
   # expect obeya.db, obeya.db.before-2 and people
   ```

   Then see that the copy is whole, as a copy that breaks off may say nothing. Both lines must be the same:

   ```
   sudo incus exec obeya -- sh -c 'cd /var/lib/tehas-obeya && find . -type f -exec sha256sum {} + | sort | sha256sum'
   sudo sh -c 'cd /root/obeya-before-going-back && find . -type f -exec sha256sum {} + | sort | sha256sum'
   ```

   It holds everybody's chats. Leave it on this machine, where only root can read it. If a later step goes wrong, stop Obeya and put this copy back in the place of the whole folder.

3. Find the files that may stay. A file may stay if its account is known, and GitHub says that this account has the login now that the file goes by. This changes nothing yet, and writes what it says to `/root/obeya-who-stays` too:

   ```
   (
     copy=/root/obeya-before-going-back
     ask() { sudo sqlite3 -readonly -separator ' ' "$copy/$1" "$2" </dev/null 2>/dev/null; }
     stay=0 all=0
     for f in $(sudo ls "$copy/people" | grep '\.db$'); do
       all=$((all + 1))
       k=$(basename "$f" .db)
       row=$(ask obeya.db "SELECT host, account FROM people WHERE key = '$k' AND account IS NOT NULL") || continue
       has=$(ask "people/$f" "SELECT count(*) FROM sqlite_master WHERE name = 'whose'") || continue
       case $has in
         0) of=$row ;;
         1) of=$(ask "people/$f" 'SELECT host, account FROM whose') || continue
            [ -z "$row" ] || [ "$row" = "$of" ] || continue ;;
         *) continue ;;
       esac
       [ -n "$of" ] || continue
       now=$(gh api --hostname "${of% *}" "user/${of#* }" --jq .login </dev/null 2>/dev/null) || continue
       [ "$k" = "$(printf %s "$now" | tr A-Z a-z | sha256sum | cut -c1-32)" ] || continue
       stay=$((stay + 1))
       echo "STAYS $k $now"
     done
     echo "$stay stay, $((all - stay)) set aside, $all files in all"
   ) | sudo tee /root/obeya-who-stays
   ```

   Whatever it can't be sure of doesn't stay. So if far fewer stay than you expect, see that `sqlite3` is there and that `gh auth status` is right, and run it again before you go on.

   This shows whose files don't stay, by the login and the number of the account, if one is known. It decides nothing:

   ```
   sudo sqlite3 -readonly -separator ' ' /root/obeya-before-going-back/obeya.db "SELECT key, login, coalesce(account, '-') FROM people ORDER BY login" | while read -r k who; do sudo grep -q "^STAYS $k " /root/obeya-who-stays </dev/null || echo "$who"; done
   ```

4. Set all other files aside. It stops if step 3 didn't see as many files as there are:

   ```
   sudo cat /root/obeya-who-stays | sudo incus exec obeya -- sh -c 'set -eu; list=$(cat); cd /var/lib/tehas-obeya/people; mkdir -p -m 700 /var/lib/tehas-obeya-aside; n=$(ls . /var/lib/tehas-obeya-aside | grep -c "\.db$" || true); case "$list" in *" set aside, $n files in all") ;; *) echo "NOT DONE: $n files are here, and step 3 says something else"; exit 1 ;; esac; for f in *; do [ -e "$f" ] || continue; case "$list" in *"STAYS ${f%%.*} "*) ;; *) mv "./$f" /var/lib/tehas-obeya-aside/ ;; esac; done; echo "$(ls | grep -c "\.db$" || true) stay, $(ls /var/lib/tehas-obeya-aside | grep -c "\.db$" || true) set aside"'
   ```

   It has to end with the same two numbers as step 3.

   This step and step 5 move files. If one of these steps breaks off, run the same line again before you go on; it takes up where it stopped. If the second run of step 5 ends without a word and with an error, look whether `obeya.db.before-2` is gone: then the first one had done it all.

   What people whose files are set aside write in v2.0.0 doesn't open by itself after you update again, and the log may not say so. A command that they share there stays with the team, and they can't take it back. Tell them so, and write to us if they need what they wrote.

   Who takes over somebody's login follows the tickets in v2.0.0 that the first one followed, and can change or stop sharing the commands that the first one shared. They see none of their chats. A command that they share themselves shows as the first owner's after you update again, and nobody can stop sharing it in v2.1.0.

5. Put the file of before back:

   ```
   sudo incus exec obeya -- sh -c 'set -eu; cd /var/lib/tehas-obeya; test -f obeya.db.before-2; mkdir -p -m 700 /var/lib/tehas-obeya-newer; for f in obeya.db obeya.db-wal obeya.db-shm; do if [ -e "$f" ]; then mv "$f" /var/lib/tehas-obeya-newer/; fi; done; if [ -e obeya.db.before-2-journal ]; then mv obeya.db.before-2-journal obeya.db-journal; fi; mv obeya.db.before-2 obeya.db'
   ```

6. Set `[annex.obeya.release] tag = "v2.0.0"` in industry's settings repository and merge it. Then have the host fetch it now. The host fetches the settings every five minutes only, and until then the command below would start the version of before. That would change the file that you have just put back:

   ```
   sudo systemctl start industry-pull.service
   sudo -u industry git -C /var/lib/industry/settings grep -h -A3 -F -e '[annex.obeya.release]' -- '*industry.toml'
   ```

   It must show `tag = "v2.0.0"`. If it shows another tag or an error, don't go on. Then start Obeya:

   ```
   sudo industry annex apply obeya
   ```

   It must say `Obeya v2.0.0 fits this industry`. If it says that Obeya doesn't answer, see "When a start takes long".

From now on a login decides again whose chats somebody sees. Whoever gives up their login after step 3 and while v2.0.0 runs leaves the chats that stayed to the next one who takes it. If the login then comes back to its first owner, they find in their chats what the other wrote meanwhile. So ask people not to change their login until you have updated again.

## Updating again

Nobody may be in Obeya until step 6 is done. Without the workshop nobody can sign in. So this stops the workshop, which signs people out and ends the work of its agents. Choose the time for it. Until step 6 is done, don't start the machine anew and run no other industry command. A page may still answer at Obeya's address meanwhile. That is no sign that the workshop came back.

1. Stop the workshop and Obeya:

   ```
   sudo incus exec workshop -- systemctl stop industry-workshop
   sudo incus exec obeya -- systemctl stop tehas-obeya
   ```

2. Keep a copy of everything again:

   ```
   sudo mkdir -m 700 /root/obeya-before-updating-again
   sudo sh -c 'incus exec obeya -- tar -cf - --numeric-owner -C /var/lib/tehas-obeya . | tar -xpf - --numeric-owner -C /root/obeya-before-updating-again'
   ```

   Both lines must be the same here too:

   ```
   sudo incus exec obeya -- sh -c 'cd /var/lib/tehas-obeya && find . -type f -exec sha256sum {} + | sort | sha256sum'
   sudo sh -c 'cd /root/obeya-before-updating-again && find . -type f -exec sha256sum {} + | sort | sha256sum'
   ```

3. Set the newer tag in industry's settings repository and merge it. Then have the host fetch it now. The host fetches the settings every five minutes only, and until then the command below would start the version of before.

   ```
   sudo systemctl start industry-pull.service
   sudo -u industry git -C /var/lib/industry/settings grep -h -A3 -F -e '[annex.obeya.release]' -- '*industry.toml'
   ```

   It must show the newer tag. If it shows another tag or an error, don't go on. Then start Obeya once, and stop it again. The files that you set aside must not be back yet:

   ```
   sudo industry annex apply obeya
   ```

   It names the newer version, as in `Obeya v2.1.0 fits this industry`. If it names another one, stop there. Then it says that the workshop could not be asked, and fails. That is right here, as the workshop is stopped. It may also say that Obeya doesn't answer, as this start changes `obeya.db` again and can take long. If it says anything else, stop and look.

   Don't run it a second time here. Wait until Obeya answers, so that the start isn't cut off:

   ```
   while :; do
     if sudo incus exec obeya -- ss -ltnp </dev/null | grep -q '"tehas-obeya"'; then echo "Obeya answers"; break; fi
     is=$(sudo incus exec obeya -- systemctl is-active tehas-obeya </dev/null || true)
     if [ "$is" != active ]; then echo "OBEYA DOES NOT RUN: $is"; break; fi
     sleep 5
   done
   ```

   Only when it has said `Obeya answers`, stop Obeya again:

   ```
   sudo incus exec obeya -- systemctl stop tehas-obeya
   ```

   Then see that the workshop is still stopped:

   ```
   sudo incus exec workshop -- systemctl is-active industry-workshop || true
   ```

   It must say `inactive` or `failed`. If it says anything else, stop the workshop again before you go on. Step 4 then says whether somebody had signed in meanwhile.

4. Carry over the days in which older chats open by themselves. Else they would begin anew. The newer Obeya's own file, in the copy from going back, still has them:

   ```
   sudo sh -euc '
     trap "echo NOT CARRIED OVER: do not let anybody sign in" EXIT
     days() { sqlite3 -readonly -separator , "$1" "SELECT day, last, held, over FROM begun"; }
     get() { incus exec obeya -- sh -c "cd /var/lib/tehas-obeya && tar -cf - \$(ls obeya.db obeya.db-wal 2>/dev/null)" </dev/null | tar -xf -; }
     want=$(days /root/obeya-before-going-back/obeya.db)
     rm -rf /root/obeya-days
     incus exec obeya -- sh -euc "cd /var/lib/tehas-obeya; if [ -e obeya.db.days ] && [ -e obeya.db.days-wal ]; then mv obeya.db.days-wal obeya.db-wal; fi; rm -f obeya.db.days obeya.db.days-wal" </dev/null
     mkdir -m 700 /root/obeya-days /root/obeya-days/after
     cd /root/obeya-days; get
     if [ -n "$want" ]; then
       sqlite3 obeya.db "INSERT INTO begun (day, last, held, over) SELECT $want WHERE NOT EXISTS (SELECT 1 FROM begun); PRAGMA wal_checkpoint(TRUNCATE)" >/dev/null
       sum=$(sha256sum < obeya.db)
       incus exec obeya -- sh -euc "cd /var/lib/tehas-obeya; cat > obeya.db.days; test \"\$(sha256sum < obeya.db.days)\" = \"$sum\"; chown --reference=obeya.db obeya.db.days; chmod --reference=obeya.db obeya.db.days; rm -f obeya.db-shm; if [ -e obeya.db-wal ]; then mv obeya.db-wal obeya.db.days-wal; fi; mv obeya.db.days obeya.db; rm -f obeya.db.days-wal" < obeya.db
     fi
     cd after; get
     has=$(days obeya.db); test "$has" = "$want"
     trap - EXIT
     if [ -n "$want" ]; then echo "the same day in both: $has"; else echo "no day in either"; fi
   '
   sudo incus exec obeya -- ls -ln /var/lib/tehas-obeya
   ```

   It has to say `the same day in both`. `no day in either` is right only if nobody had signed in to v2.1.0 before you went back. If it says `NOT CARRIED OVER` or breaks off, run the same line again. If it says so again, leave the workshop stopped, so that nobody can sign in, and write to us. In the list, `obeya.db` must have the same owner and rights as `obeya.db.before-2`.

5. Look first that both are still stopped:

   ```
   sudo incus exec workshop -- systemctl is-active industry-workshop || true
   sudo incus exec obeya -- systemctl is-active tehas-obeya || true
   ```

   Each must say `inactive` or `failed`. If the first says anything else, stop the workshop again before you go on. If the second does, stop both again as in step 1, and run step 4 once more.

   Then put back the files that you set aside. A file of the same name that v2.0.0 has made meanwhile may hold somebody's chats, so it is kept in a folder of its own:

   ```
   sudo incus exec obeya -- sh -c 'set -eu; mkdir -p -m 700 /var/lib/tehas-obeya-meanwhile; if [ -d /var/lib/tehas-obeya-aside ]; then cd /var/lib/tehas-obeya-aside; for f in *; do [ -e "$f" ] || continue; for g in "/var/lib/tehas-obeya/people/${f%%.*}" "/var/lib/tehas-obeya/people/${f%%.*}".*; do if [ -e "$g" ]; then mv "$g" /var/lib/tehas-obeya-meanwhile/; fi; done; done; cd /; mv /var/lib/tehas-obeya-aside /var/lib/tehas-obeya-back; fi; cd /var/lib/tehas-obeya-back; for f in *; do [ -e "$f" ] || continue; mv "./$f" /var/lib/tehas-obeya/people/; done; cd /; rmdir /var/lib/tehas-obeya-back; ls /var/lib/tehas-obeya-meanwhile'
   ```

   If this step breaks off, run the same line again before you go on; it takes up where it stopped. If the second run says that `tehas-obeya-back` isn't there, the first one had done it all. If the step names files at its end, write to us before you delete them.

6. Start both. The second command must end with 0. If it says that Obeya doesn't answer, see "When a start takes long":

   ```
   sudo incus exec workshop -- systemctl start industry-workshop
   sudo industry annex apply obeya
   ```

7. Read the log:

   ```
   sudo incus exec obeya -- journalctl -u tehas-obeya -n 50 --no-pager
   ```

   It names the new last day for going back. The 30 days in which older chats open by themselves go on from the first update, as if you hadn't gone back, and by the same rule, also for somebody who took over a login meanwhile. Look again on the days after, once people have signed in. When somebody signs in whose file waits for whoever runs Obeya, the log says so in most cases, once after each start. Then nothing is lost: leave the file where it is, don't rename or delete it, and write to us. Do the same if somebody tells you that they can't get into Obeya.

## The copies you made

They hold what people delete later too, and Obeya knows nothing of them. Keep them until you have updated again, as that needs them. Then delete them once everything works, and at the latest on the day that the log names:

```
sudo rm -r /root/obeya-before-going-back /root/obeya-before-updating-again /root/obeya-days /root/obeya-who-stays
sudo incus exec obeya -- rm -r /var/lib/tehas-obeya-newer
```

Keep `/var/lib/tehas-obeya-meanwhile` until its files are dealt with. If you go back again before that, give it another name first, such as `/var/lib/obeya-meanwhile-1`. If it is empty, remove it:

```
sudo incus exec obeya -- sh -c 'rmdir /var/lib/tehas-obeya-meanwhile || mv /var/lib/tehas-obeya-meanwhile /var/lib/obeya-meanwhile-1'
```

`/root/obeya-before-opening` is not of these steps: it was made when somebody's older chats were opened, see step 8 of [Opening somebody's older chats](opening-older-chats.md). Once Obeya has run since then it is no way back any more, so delete it.
