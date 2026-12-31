from datetime import timedelta


cage_runs = "pgrep -u tester -f 'cage -s'"


def as_tester(command):
    return f"su - tester -c '{command}'"


machine.wait_for_unit("greetd.service", timeout=timedelta(minutes=5))
machine.wait_until_tty_matches("1", "Username", timeout=timedelta(minutes=2))
machine.send_chars("tester\n")
machine.wait_until_tty_matches("1", "Password", timeout=timedelta(minutes=1))
machine.send_chars("test\n")

with subtest("the login opens kitty with tmux in it"):
    machine.wait_until_succeeds(as_tester("tmux list-clients -t main | grep -q ."), timeout=timedelta(minutes=2))
    machine.succeed(cage_runs, "pgrep -u tester kitty")

with subtest("the keys follow the layout of the host"):
    machine.wait_until_succeeds(as_tester("tmux capture-pane -p -t main | grep -q ."), timeout=timedelta(minutes=1))
    for _ in range(3):
        machine.send_key("q")
    machine.wait_until_succeeds(as_tester("tmux capture-pane -p -t main | grep -q aaa"), timeout=timedelta(seconds=30))
    machine.screenshot("terminal")

with subtest("leaving the shell goes back to the login screen"):
    machine.succeed(as_tester("tmux kill-server"))
    machine.wait_until_fails(cage_runs, timeout=timedelta(seconds=30))
    machine.wait_until_tty_matches("1", "Username|Password", timeout=timedelta(minutes=1))
