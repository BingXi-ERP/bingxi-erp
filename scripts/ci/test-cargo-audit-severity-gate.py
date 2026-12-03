import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ACTION = Path(__file__).resolve().parents[2] / ".github" / "actions" / "vuln-scan" / "action.yml"
STEP_NAME = "Rust 依赖漏洞审计（cargo audit · high/critical 阻塞 CI）"
MISSING = object()


def extract_cargo_audit_gate():
    lines = ACTION.read_text(encoding="utf-8").splitlines()
    step_start = next(i for i, line in enumerate(lines) if line.strip() == f"- name: {STEP_NAME}")
    run_start = next(i for i in range(step_start + 1, len(lines)) if lines[i].strip() == "run: |")
    block = []
    for line in lines[run_start + 1:]:
        if line.strip() and not line.startswith("        "):
            break
        block.append(line[8:] if line.startswith("        ") else "")
    python_start = next(i for i, line in enumerate(block) if line.startswith('python3 - "$R"'))
    python_end = next(i for i in range(python_start + 1, len(block)) if block[i] == "PY")
    return "\n".join(block[python_start + 1:python_end]) + "\n"


def advisory(severity=MISSING, advisory_id="RUSTSEC-2026-0436", title="Malformed input can panic", cvss=MISSING):
    value = {
        "id": advisory_id,
        "title": title,
    }
    if severity is not MISSING:
        value["severity"] = severity
    if cvss is not MISSING:
        value["cvss"] = cvss
    return value


def vulnerability(severity=MISSING, advisory_id="RUSTSEC-2026-0436", title="Malformed input can panic", cvss=MISSING):
    return {
        "advisory": advisory(severity, advisory_id, title, cvss),
        "package": {"name": "calamine", "version": "0.36.1"},
    }


def run_gate(items, *, found=True, count=None, rc=None):
    report = {
        "vulnerabilities": {
            "found": found,
            "count": len(items) if count is None else count,
            "list": items,
        },
        "warnings": {},
    }
    with tempfile.TemporaryDirectory(prefix="cargo-audit-severity-gate-") as tmp:
        root = Path(tmp)
        (root / "cargo-audit.json").write_text(json.dumps(report, ensure_ascii=False), encoding="utf-8")
        gate = root / "gate.py"
        gate.write_text(extract_cargo_audit_gate(), encoding="utf-8")
        env = os.environ.copy()
        env["PYTHONIOENCODING"] = "utf-8"
        result = subprocess.run(
            [sys.executable, str(gate), str(root), str(rc if rc is not None else (1 if items else 0))],
            capture_output=True,
            text=True,
            encoding="utf-8",
            env=env,
            check=False,
        )
        details = root / "cargo-audit-details.txt"
        result.details = details.read_text(encoding="utf-8") if details.exists() else ""
        return result


class CargoAuditSeverityGateTest(unittest.TestCase):
    def test_missing_severity_is_rejected(self):
        result = run_gate([vulnerability()])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_null_severity_is_rejected(self):
        result = run_gate([vulnerability(None)])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_unrecognized_severity_is_rejected(self):
        result = run_gate([vulnerability("unrated")])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_known_non_blocking_severities_are_allowed(self):
        result = run_gate([
            vulnerability("low", "RUSTSEC-LOW"),
            vulnerability("moderate", "RUSTSEC-MODERATE"),
            vulnerability("medium", "RUSTSEC-MEDIUM"),
        ])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_high_and_critical_severities_are_rejected(self):
        for severity in ("high", "critical"):
            with self.subTest(severity=severity):
                result = run_gate([vulnerability(severity)])
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_empty_report_is_allowed(self):
        result = run_gate([], found=False, count=0, rc=0)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_exit_code_one_with_empty_report_is_rejected(self):
        result = run_gate([], found=False, count=0, rc=1)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_exit_code_zero_with_nonempty_report_is_rejected(self):
        result = run_gate([vulnerability("low", "RUSTSEC-LOW")], rc=0)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_invalid_exit_code_reports_gate_error_without_name_error(self):
        result = run_gate([], found=False, count=0, rc=2)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("::error::cargo audit 退出码无效", result.stdout)
        self.assertNotIn("NameError", result.stderr)

    def test_cvss_v31_high_and_critical_without_severity_are_rejected(self):
        vectors = [
            "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H",
            "CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H",
        ]
        for vector in vectors:
            with self.subTest(vector=vector):
                result = run_gate([vulnerability(cvss=vector)])
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_cvss_v31_medium_and_low_without_severity_are_allowed(self):
        vectors = [
            "CVSS:3.1/AV:N/AC:H/PR:N/UI:N/S:U/C:L/I:H/A:N",
            "CVSS:3.1/AV:L/AC:H/PR:H/UI:R/S:U/C:L/I:L/A:N",
        ]
        for vector in vectors:
            with self.subTest(vector=vector):
                result = run_gate([vulnerability(cvss=vector)])
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_scope_changed_rounds_only_after_multiplying(self):
        result = run_gate([
            vulnerability(cvss="CVSS:3.1/AV:N/AC:L/PR:H/UI:R/S:C/C:N/I:L/A:H")
        ])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("[medium]", result.details)
        self.assertIn("cvss=6.9", result.details)

    def test_cvss_v40_is_rejected_until_explicitly_supported(self):
        result = run_gate([
            vulnerability(cvss="CVSS:4.0/AV:L/AC:L/AT:N/PR:N/UI:P/VC:H/VI:N/VA:N/SC:N/SI:N/SA:N")
        ])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_malformed_cvss_is_rejected(self):
        result = run_gate([vulnerability(cvss="CVSS:3.1/AV:N/AC:L")])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_severity_and_cvss_use_the_higher_risk(self):
        result = run_gate([
            vulnerability("low", cvss="CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:N/I:N/A:H")
        ])
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_report_count_must_match_list_length(self):
        result = run_gate([vulnerability("low")], count=0)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_found_false_with_items_is_rejected(self):
        result = run_gate([vulnerability("low")], found=False)
        self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_utf8_report_is_parsed_explicitly(self):
        result = run_gate([vulnerability("low", title="中文漏洞公告")])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
