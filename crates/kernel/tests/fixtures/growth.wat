(module
  (memory $a 1 8) (memory $b 1 8)
  (table $x 1 8 funcref) (table $y 1 8 funcref)
  (func (export "grow-a") (param i32) (result i32) local.get 0 memory.grow $a)
  (func (export "grow-b") (param i32) (result i32) local.get 0 memory.grow $b)
  (func (export "grow-x") (param i32) (result i32) ref.null func local.get 0 table.grow $x)
  (func (export "grow-y") (param i32) (result i32) ref.null func local.get 0 table.grow $y))
