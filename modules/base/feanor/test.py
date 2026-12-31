machine.wait_for_unit("multi-user.target")

status, output = machine.execute("feanor hello a 'b c'")
assert status == 3, f"feanor hello exited {status}, not the code of feanor-hello"
assert output.strip() == "hello a b c contract=1", output

overview = machine.succeed("feanor --help")
assert "hello" in overview and "Prints its arguments" in overview, overview
assert machine.succeed("feanor help") == overview

status, output = machine.execute("feanor future 2>&1")
assert status == 1, f"feanor future exited {status}"
assert "contract 2" in output and "contract 1" in output, output

status, output = machine.execute("feanor nowhere 2>&1")
assert status == 1, f"feanor nowhere exited {status}"
assert "unknown command `nowhere`" in output, output

machine.succeed("feanor check-docs --help")
