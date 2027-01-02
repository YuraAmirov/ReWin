# ReWin FAQ

## Does ReWin debloat Windows or remove built-in apps?

No. ReWin does not currently remove or disable Windows components. Installing an alternative
leaves the original Windows feature in place.

## Does ReWin remove Copilot or other AI features?

No. Removing Copilot or other Windows AI features is outside ReWin's current scope. Under
[ReWin's operation policy](../AGENTS.md#declarative-operation-model), `DisableSupportedFeature` stays
unimplemented until the specific Windows feature has a documented, supported API and a rollback plan.

## Does ReWin disable Windows telemetry?

No. Changing Windows telemetry settings is outside ReWin's scope.

## Does ReWin replace Windows Search or remove Bing results from Start?

No. Flow Launcher is a separate launcher. It does not replace the Windows Search index or the
Start menu.

## What does ReWin actually do?

ReWin offers open-source alternatives to built-in Windows workflows, one installation at a time.
You choose one, review the installation plan and confirm before ReWin installs anything. It
never applies changes on its own.
