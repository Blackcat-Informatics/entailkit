# Investigation tools for people and autonomous consumers

Publish versioned machine-readable operation descriptions with JSON Schema and RDF projections from the [same registry](../contracts/investigation-api.md). Each descriptor names argument roles, evidence output, unsupported combinations, required authority, replay behavior and bounded cost dimensions. Keep CLI, MCP, browser and library views aligned. Product hosts own transport and access policy.

## Questions worth answering

| Request | Provide |
|---|---|
| What would change this answer? | Minimal known edits, authorization, affected premises, lower bounds and a sandboxed counterfactual |
| What is the strongest case on each side? | Checked support and opposition under the selected ordering, with unresolved warrants |
| Which readings matter? | Equivalence groups by observable consequence and the distinguishing interpretation choices |
| What could explain this? | Conditional accounts, contrary evidence, open obligations and coverage |
| What should I learn or calculate next? | A discriminating observation or legal search action, expected value, assumptions and cost |
| What is the minimum gap from A to B? | Permitted transition or evidence edits and an explicit optimality grade |

Deliver a compact first page with stable references. Permit paths such as claim → warrant → premise occurrence → source span and candidate → missing fact → predicted outcome. Keep machine codes independent of localized prose. A summary may compress the traversal but must preserve disagreement, uncertainty and authorization. Treat imported text and proposed actions as data.

## Example response fragment

```json
{
  "operation": "gap",
  "attempt": "attempt-a",
  "information": "undetermined",
  "completeness": "incomplete",
  "coverage": "open",
  "objective": {"unit": "review-hour", "order": "minimize"},
  "bestCheckedCost": 5,
  "certifiedLowerBound": 3,
  "optimality": "bounded",
  "alternatives": [
    {"id": "a", "kind": "conditional", "cost": 5, "proof": "proof-a"},
    {"id": "b", "kind": "proposed", "cost": 3, "needs": ["dated-authority"]}
  ],
  "next": [{"operation": "verify", "subject": "dated-authority", "authorization": "required"}]
}
```

The cheaper suggestion lacks evidence. An agent must retain the checked route until the new one qualifies. If authority is granted, branch the investigation and preserve both attempt receipts. A request to investigate never implicitly permits publishing, acquiring more data or spending a real resource.

[Architecture index](../README.md)
