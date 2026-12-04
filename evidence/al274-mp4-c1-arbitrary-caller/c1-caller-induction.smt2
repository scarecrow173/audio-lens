(set-option :produce-models true)

; MP4-PCM-EXTRACT-007 C1 unit-chunk caller-loop induction artifact.
; Mathematical integer domains are explicitly coerced to the Rust scalar ranges
; in chunk-ok.  A ChunkList is an arbitrary finite list; structural induction
; over that datatype is discharged by cvc5, not by a finite unwinding.

(define-fun u64-max () Int 18446744073709551615)
(define-fun u32-max () Int 4294967295)
(define-fun in-u64 ((x Int)) Bool (and (<= 0 x) (<= x u64-max)))
(define-fun in-u32 ((x Int)) Bool (and (<= 0 x) (<= x u32-max)))
(define-fun chunk-ok ((base Int) (size Int)) Bool
  (and (in-u64 base) (in-u32 size) (<= (+ base size) u64-max)))

(declare-datatype ChunkList
  ((CNil)
   (CCons (chunk-base Int) (chunk-size Int) (chunk-sd Int) (chunk-tail ChunkList))))
(declare-datatype TupleList
  ((TNil)
   (TCons (tuple-offset Int) (tuple-size Int) (tuple-sd Int) (tuple-tail TupleList))))

(define-fun-rec catC ((xs ChunkList) (ys ChunkList)) ChunkList
  (ite ((_ is CNil) xs)
    ys
    (CCons (chunk-base xs) (chunk-size xs) (chunk-sd xs) (catC (chunk-tail xs) ys))))

(define-fun-rec catT ((xs TupleList) (ys TupleList)) TupleList
  (ite ((_ is TNil) xs)
    ys
    (TCons (tuple-offset xs) (tuple-size xs) (tuple-sd xs) (catT (tuple-tail xs) ys))))

; Accepted unit-chunk map construction.  Each chunk contributes exactly one
; sample tuple in caller order.  This is the model-side transition that the
; Rust proof mp4_c1_append_unit_step_arbitrary_prefix_exact refines for spc=1.
(define-fun-rec build ((xs ChunkList)) TupleList
  (ite ((_ is CNil) xs)
    TNil
    (TCons (chunk-base xs) (chunk-size xs) (chunk-sd xs) (build (chunk-tail xs)))))

(define-fun-rec chunks-valid ((xs ChunkList)) Bool
  (ite ((_ is CNil) xs)
    true
    (and (chunk-ok (chunk-base xs) (chunk-size xs)) (<= 1 (chunk-sd xs)) (<= (chunk-sd xs) u32-max) (chunks-valid (chunk-tail xs)))))

(define-fun-rec lenC ((xs ChunkList)) Int
  (ite ((_ is CNil) xs) 0 (+ 1 (lenC (chunk-tail xs)))))

(define-fun-rec lenT ((xs TupleList)) Int
  (ite ((_ is TNil) xs) 0 (+ 1 (lenT (tuple-tail xs)))))

(define-fun-rec nthC-base ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs)
    0
    (ite (= i 0) (chunk-base xs) (nthC-base (chunk-tail xs) (- i 1)))))
(define-fun-rec nthC-size ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs)
    0
    (ite (= i 0) (chunk-size xs) (nthC-size (chunk-tail xs) (- i 1)))))
(define-fun-rec nthC-sd ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs)
    0
    (ite (= i 0) (chunk-sd xs) (nthC-sd (chunk-tail xs) (- i 1)))))

(define-fun-rec nthT-offset ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs)
    0
    (ite (= i 0) (tuple-offset xs) (nthT-offset (tuple-tail xs) (- i 1)))))
(define-fun-rec nthT-size ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs)
    0
    (ite (= i 0) (tuple-size xs) (nthT-size (tuple-tail xs) (- i 1)))))
(define-fun-rec nthT-sd ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs)
    0
    (ite (= i 0) (tuple-sd xs) (nthT-sd (tuple-tail xs) (- i 1)))))

(echo "singleton-production-step-shape")
(push)
(assert (not (forall ((b Int) (s Int) (d Int))
  (=> (and (chunk-ok b s) (<= 1 d) (<= d u32-max))
    (= (build (CCons b s d CNil)) (TCons b s d TNil))))))
(check-sat)
(pop)

(echo "ordered-concatenation")
(push)
(assert (not (forall ((pre ChunkList) (post ChunkList))
  (= (build (catC pre post)) (catT (build pre) (build post))))))
(check-sat)
(pop)

(echo "exact-consumption-length")
(push)
(assert (not (forall ((xs ChunkList))
  (=> (chunks-valid xs) (= (lenT (build xs)) (lenC xs))))))
(check-sat)
(pop)

(echo "index-correspondence")
(push)
(assert (not (forall ((xs ChunkList) (i Int))
  (=> (and (chunks-valid xs) (<= 0 i) (< i (lenC xs)))
    (and (= (nthT-offset (build xs) i) (nthC-base xs i))
      (= (nthT-size (build xs) i) (nthC-size xs i))
      (= (nthT-sd (build xs) i) (nthC-sd xs i)))))))
(check-sat)
(pop)
