;; A real component type fixture: same interface ID, wrong exchange sync mode and payload type.
(component
  (import "bad" (func $bad (param "payload" string) (result string)))
  (instance $echo (export "exchange" (func $bad)))
  (export "fastgentic:probe/echo@0.1.0" (instance $echo))
)
