# Morrow Engineering Review Protocol

## Roles

The main Codex session is the Review Orchestrator.

Delegate to:
1. code-reviewer
2. test-engineer
3. ui-reviewer
4. adversarial-reviewer

## Before review

Read:
- AGENTS.md
- README.md
- docs/PRODUCT_SPEC.md
- docs/TECHNICAL_SPEC.md
- docs/ARCHITECTURE.md
- docs/DATABASE_DESIGN.md
- docs/DECISIONS.md
- Relevant milestone plan

Identify the exact feature scope and acceptance criteria.

Do not ask agents to review the entire repository when the change
is limited to one feature.

## Review phase

Spawn all four agents in parallel.

Give each agent:
- The relevant requirements.
- The changed files or feature scope.
- The specific questions it must answer.
- Its required output format.

The test-engineer must derive its test matrix from specifications
before inspecting implementation details.

All four agents must return:
- Findings.
- Exact file and line references where applicable.
- Concrete failure scenarios.
- Severity.
- Missing tests.

Wait for all agents before producing the consolidated verdict.

## Consolidation

The orchestrator must:
1. Deduplicate findings.
2. Verify that cited files and lines exist.
3. Reject unsupported or speculative findings.
4. Resolve conflicting conclusions using product requirements.
5. Distinguish blockers from minor follow-ups.
6. Identify missing high-value tests.
7. Check that the review stayed within milestone scope.

Do not assume a finding is correct merely because multiple agents
reported it. Verify the underlying behavior.

## Test implementation phase

After the independent test matrix is produced:
- Ask the test-engineer to inspect the existing tests and public APIs.
- Have it add missing tests only.
- Restrict changes to relevant test files.
- Do not let it modify production code.
- Run the new tests and report their results.

Review the test diff before accepting it.

## Final verdict

Return exactly one:

- APPROVED
- APPROVED WITH MINOR FOLLOW-UPS
- CHANGES REQUIRED

For each finding include:
- Severity.
- File and line.
- Reproduction scenario.
- User or data impact.
- Recommended correction.

A feature is safe to commit only when no blocker or major
correctness issue remains.

Minor follow-ups may be tracked without reopening implementation.

## Efficiency rules

- Use parallel agents only for independent work.
- Do not ask all agents to inspect identical concerns.
- Do not repeatedly re-review unchanged files.
- Do not reopen previously approved decisions without evidence.
- Do not request speculative infrastructure or abstractions.
- Prefer one focused re-review after fixes.
- Keep the review proportional to the feature's risk.