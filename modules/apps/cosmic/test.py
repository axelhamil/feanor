from datetime import timedelta

machine.wait_for_unit("graphical.target", timeout=timedelta(minutes=5))
machine.wait_until_succeeds("pgrep -u tester -f cosmic-panel", timeout=timedelta(minutes=4))
machine.wait_for_unit("graphical-session.target", "tester", timeout=timedelta(minutes=4))
machine.screenshot("desktop")
