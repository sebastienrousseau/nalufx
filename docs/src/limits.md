# What NaluFX does not do

- **It does not give investment advice.** Forecasts and allocations are
  for research and analysis; the disclaimer is in the CLI help, the API
  contract and every report.
- **It does not trade.** There is no order execution and no broker
  connectivity.
- **It does not let a language model compute anything.** A model writes
  the narrative about figures the engine computed; its reply must match a
  schema and is never read as a number.
- **It does not guess.** Bounds no weights can meet, a series too short
  for its seasonal cycle, or a solver that fails is an error, not a
  substitute value.
- **It has no graphical interface.** It is a command line, a terminal
  interface, an HTTP API and libraries.
- **`nalufx tui` does not run on Windows yet**; the other commands do.
