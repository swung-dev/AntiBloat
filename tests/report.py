"""One line for every check, and whether all of them were fine."""


class Report:
    def __init__(self):
        self.failed = []

    def part(self, name):
        print(f"\n{name}")

    def check(self, name, good, more=""):
        print(f"  {'ok     ' if good else 'FAILED '} {name}{f': {more}' if more else ''}", flush=True)
        if not good:
            self.failed.append(name)
        return bool(good)

    def say(self, text):
        print(f"  {text}", flush=True)
