# Guía de verificación

## El problema

Un cambio puede romper el repo de maneras cada vez más profundas: un doc que ya no coincide con la memoria, código mal formateado, una dependencia vulnerable, una función que da un número equivocado, dos reglas que se contradicen. Cada nivel de verificación atrapa una clase de error más profunda que el anterior, y cuesta más. Ningún nivel sustituye a los de abajo: cada uno responde a una pregunta distinta.

## La escalera

Del más barato al más fuerte. "Nivel pla-verify" dice dónde corre hoy cada nivel. Los costes son medidos (m) o estimados (e), con 4 núcleos y caché caliente.

| Nivel | Qué garantiza | Qué NO garantiza | Herramientas | En plalast hoy | Nivel de `pla-verify` | Coste aprox. |
|---|---|---|---|---|---|---|
| L0 Coherencia con el cerebro | Cada doc generado coincide byte a byte con `memory.json`; la memoria está bien formada | Que la memoria diga algo cierto | `pla-build`, `pla-lint` (propios) | en uso: `pla-build --check`, `pla-lint memory modules` | consistency | 0,5 s (m) |
| L1 Estilo y lint estático | Formato uniforme y patrones de error comunes ausentes | Que el código haga lo que debe | [rustfmt](https://github.com/rust-lang/rustfmt), [clippy](https://github.com/rust-lang/rust-clippy) | en uso: `pla-lint rust` | logic | 0,5 s (m); 5-20 s tras un cambio (e) |
| L2 Dependencias y secretos | Ninguna dependencia con aviso RustSec conocido; ningún secreto ni dato personal en los ficheros | Dependencias sin aviso pero malas; avisos aún no publicados | [cargo-audit](https://github.com/rustsec/rustsec) | en uso, pero en `pla-audit secrets deps`, no en `pla-verify` | fuera: `pla-audit` | 0,2 s (m, `repo`) |
| L3 Tests de ejemplo | Los casos escritos dan el resultado esperado | Los casos que nadie escribió | `cargo test` | en uso: `tests/wiring.rs`, `tests/fantastic.rs`, `tests/logic.rs` | logic | 0,8 s (m); +2-3 s si recompila |
| L4 Tests de contrato | Una función cumple en ejecución el contrato (`requires`/`ensures`) que la prueba formal declara | Contratos que aún no existen | `cargo test` + `src/verified.rs` | parcial: pocos contratos, `formal_contracts` en `tests/logic.rs` | logic | incluido en L3 |
| L5 Propiedades, mutación y fuzzing | Una propiedad se cumple en miles de entradas al azar; los tests detectan fallos inyectados; entradas hostiles no rompen | Que valga para todas las entradas (no es prueba) | [proptest](https://github.com/proptest-rs/proptest), [cargo-mutants](https://github.com/sourcefrog/cargo-mutants), [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), [Miri](https://github.com/rust-lang/miri) | candidato: nada instalado | sin nivel (sería logic) | segundos a minutos (e) |
| L6 Model checking acotado | Ninguna violación hasta una cota de tamaño o pasos | Nada más allá de la cota | [Kani](https://github.com/model-checking/kani) | candidato | sin nivel (sería formal) | segundos a minutos (e) |
| L7 Consistencia de reglas por SAT | Las cláusulas de las reglas tienen un modelo; si no, qué reglas chocan. SAT se certifica con un testigo; UNSAT, con un teorema de Lean sobre el conflicto mínimo | Que la cláusula diga lo mismo que la prosa; más de 12 átomos libres sin certificar | [CaDiCaL](https://github.com/arminbiere/cadical) (crate [`cadical`](https://crates.io/crates/cadical)); UNSAT: [drat-trim](https://github.com/marijnheule/drat-trim), [cake_lpr](https://github.com/tanyongkiam/cake_lpr), el chequeador LRAT de `bv_decide` en [Lean 4](https://github.com/leanprover/lean4) | en uso: `pla-lint memory` (`src/formal.rs` con CaDiCaL (crate `cadical`): parser, SAT, conflicto; modelos recomprobados por `formal::eval`, UNSAT por enumeración), UNSAT certificado en Lean por `decide` sobre el conflicto mínimo (hasta 12 átomos) | consistency | 1-2 s todos los ámbitos (e) |
| L8 Verificación deductiva de Rust | El código cumple su contrato para todas las entradas | Lo que el contrato no dice; código fuera de `verus!` | [Verus](https://github.com/verus-lang/verus); candidatos: [Creusot](https://github.com/creusot-rs/creusot), [Prusti](https://github.com/prusti/prusti), [Aeneas](https://github.com/AeneasVerif/aeneas) | parcial: `cargo verus verify` sobre 6 funciones de `src/verified.rs`, entre ellas el evaluador de fórmulas y la búsqueda exhaustiva que confirma las contradicciones, ya dentro de `pla-verify formal` | formal | 0,5 s (m) |
| L9 Prueba en asistente | Un kernel pequeño comprueba el teorema, independiente del solver | Que el enunciado modele bien la regla | [Lean 4](https://github.com/leanprover/lean4) (Mathlib no hace falta) | parcial: `agents/lean`, testigos SAT por `decide`, para toda configuración permitida de los params (hasta 8 átomos de config) (UNSAT certificado en Lean por `decide` sobre el conflicto mínimo, hasta 12 átomos) y cada fórmula, releída por el parser de Lean, igual a nuestra traducción; `lake build` corre en `pla-verify formal` | formal | 1-3 s caliente, 5-15 s la primera vez (e) |
| Revisión humana | Que una persona vio qué cambió y por qué | Nada por sí sola: es la última capa, no la primera | `git status` | en uso: `pla-verify` lista los ficheros cambiados | human | minutos |

Z3 y Dafny no se usan: sus versiones actuales no están confirmadas.

## Dónde estamos

Verde L0-L3 y L7, ámbar L4, L8 y L9, vacío L5 y L6.

```
L0 [#]  L1 [#]  L2 [#*]  L3 [#]  L4 [~]  L5 [ ]  L6 [ ]  L7 [#]  L8 [~]  L9 [~]  H [#]
# en uso   ~ parcial   [ ] candidato o planeado   * fuera de pla-verify
```

Lo sólido es la parte baja. Lo formal es pequeño: seis funciones con prueba, pocos contratos con test y treinta reglas, todas certificadas en Lean (29 por su proposición y 1 por la unión). L2 funciona, pero hay que acordarse de lanzar `pla-audit` aparte.

## El método

Antes de cada commit, en este orden (de lo barato a lo caro, parando en el primer fallo):

1. `cargo run --release --bin pla-build` si cambió `memory.json` (nunca se edita un fichero generado) y luego `cargo run --release --bin pla-verify`.
2. Lee lo que dijo cada nivel: `consistency`, `logic`, `formal` y la lista `human`. Un nivel saltado (por ejemplo Verus no instalado) se dice en el informe, nunca se oculta.
3. `cargo run --release --bin pla-audit -- secrets deps` (L2), porque `pla-verify` no lo lanza.
4. Si algo falla: corrige el código o el contrato. Nunca debilites el test, la prueba ni el lint para que pasen.
5. Si añades una función pura con contrato claro: va en `src/verified.rs` con `requires`/`ensures` y su test en `tests/logic.rs` para el mismo contrato. Los números salen de `pla-calc`, no de la cabeza.
6. Si cambias una regla o premisa: `pla-verify formal` imprime la escalera de estrellas de 1 a 5 de cada regla (una línea por regla con más de una estrella y un resumen); se calcula en cada ejecución, sin guardarla:

| Estrellas | Significa | Nivel |
|---|---|---|
| 1 | declarada: nombre único, resuelve un problema, renderizada y con un tipo | L0 |
| 2 | formalizada: cláusula cargada, no obsoleta (hash del texto; una obsoleta además es un error de `pla-lint`, no solo una estrella perdida) y no vacía | L0 |
| 3 | consistente en su categoría | L7 |
| 4 | consistente con todas, con el modelo recomprobado por otra implementación | L7 |
| 5 | certificada por `lake build` | L9 |

*All-to-all compatible* no tiene fórmula: la certifica la comprobación de la unión (estrella 2 si la unión comparte átomos entre categorías, 4 si es consistente, 5 si Lean prueba «all/every allowed config»).

Las reglas viven en `config.fantastics`: cada una con su id semántico, su `order`, su `type`, su `proposition` (la fórmula, o `union`), su `explanation` (el texto de AGENTS.md), sus `notes` y su `text_hash`; los átomos, en `config.atoms`. Una regla sin proposición es un error de `pla-lint` (formal-covered), y una proposición obsoleta también (clause-fresh): revisa la proposición y guarda el hash nuevo. Sin `lake` el máximo es 4 y se dice con su motivo.

7. Pasadas 3 rondas del ciclo sin que los checks pasen, el orquestador para e informa.

## Riesgos y decisiones abiertas

- Decidido: CaDiCaL (crate `cadical` 0.1.16, que incluye CaDiCaL 1.9.5) sustituye a splr el 2026-12-10: splr dio un UNSAT erróneo con el eliminador apagado y fallaba una aserción de depuración. CaDiCaL admite assumptions: cada consulta construye un solver nuevo y los valores fijos entran como assumptions. Compilar el crate necesita un compilador de C++.
- Un SAT (consistente) se certifica con un testigo que Lean comprueba con `decide`. Un UNSAT (contradicción, tautología o cláusula insatisfacible) también es un teorema de Lean sobre el conjunto mínimo de reglas en conflicto, probado por `decide` en el kernel sin axiomas, hasta 12 átomos libres; por encima solo es la palabra del solver. El chequeador LRAT de `bv_decide` no se usa: necesita un axioma nativo.
- Una cláusula es un modelo de la regla en prosa, no la regla: "todos los modelos son erróneos, algunos son útiles".
- Z3 (el "latest" varió entre llamadas) y Dafny (v4.11.0 parece vieja): versiones sin confirmar, no se usan.
- Los costes marcados (e) son órdenes de magnitud; si uno medido triplica su estimación, va a `primary.log`.

## Fuentes

Todos los enlaces están en la tabla, comprobados en GitHub el 2026-12-01. Prusti cambió de `viperproject/prusti-dev` a `prusti/prusti`. Los tiempos vienen de una medición en una máquina de 4 núcleos; lo que no se midió está marcado (e).
