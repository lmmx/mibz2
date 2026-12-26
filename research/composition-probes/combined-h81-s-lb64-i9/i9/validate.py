"""Schema-2 registration check and dry-run validator (no timing, no queue action)."""
import json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT))
from frontier.tools.experiment_lifecycle import validate_registration

def main():
    plan_path = ROOT / "bench/cooperative/bench-combined-h81-lb64-i9.json"
    plan = json.loads(plan_path.read_text())
    errs = validate_registration(plan)
    assert not errs, f"registration errors: {errs}"
    print(f"OK: {plan_path.name} passed schema-2 validation")

if __name__ == "__main__":
    main()
