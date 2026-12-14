(set-option :produce-models true)

; MP4-PCM-EXTRACT-007 C1 spc=1 caller-loop result induction artifact.
; A UnitChunk is the zipped caller input for one chunk: chunk base, the size
; entry visible at the current sample index (or exhaustion), and sd.  Integer
; domains are explicitly coerced to Rust scalar ranges in unit-step-ok.

(define-fun u64-max () Int 18446744073709551615)
(define-fun u32-max () Int 4294967295)
(define-fun in-u64 ((x Int)) Bool (and (<= 0 x) (<= x u64-max)))
(define-fun in-u32 ((x Int)) Bool (and (<= 0 x) (<= x u32-max)))

(declare-datatype MaybeSize
  ((NoSize) (SomeSize (size-val Int))))
(declare-datatype ChunkList
  ((CNil)
   (CCons (chunk-base Int) (chunk-size-opt MaybeSize) (chunk-sd Int) (chunk-tail ChunkList))))
(declare-datatype TupleList
  ((TNil)
   (TCons (tuple-offset Int) (tuple-size Int) (tuple-sd Int) (tuple-tail TupleList))))
(declare-datatype BuildResult
  ((BError) (BSuccess (result-tuples TupleList))))

(define-fun unit-step-ok ((base Int) (size-opt MaybeSize) (sd Int)) Bool
  (and (in-u64 base)
    ((_ is SomeSize) size-opt)
    (in-u32 (size-val size-opt))
    (<= 1 sd) (<= sd u32-max)
    (<= (+ base (size-val size-opt)) u64-max)))

(define-fun-rec catC ((xs ChunkList) (ys ChunkList)) ChunkList
  (ite ((_ is CNil) xs)
    ys
    (CCons (chunk-base xs) (chunk-size-opt xs) (chunk-sd xs) (catC (chunk-tail xs) ys))))

(define-fun-rec catT ((xs TupleList) (ys TupleList)) TupleList
  (ite ((_ is TNil) xs)
    ys
    (TCons (tuple-offset xs) (tuple-size xs) (tuple-sd xs) (catT (tuple-tail xs) ys))))

; Elementwise caller transition view.  This helper is the ordered tuple stream
; generated before result collapse; build's success result is separately tied
; to it by result-tuples-correspondence.
(define-fun-rec build-tuples ((xs ChunkList)) TupleList
  (ite ((_ is CNil) xs)
    TNil
    (ite (unit-step-ok (chunk-base xs) (chunk-size-opt xs) (chunk-sd xs))
      (TCons (chunk-base xs) (size-val (chunk-size-opt xs)) (chunk-sd xs) (build-tuples (chunk-tail xs)))
      TNil)))

; Result-level caller loop.  The local partial tuple/error state is not returned
; by build_chunk_map: any missing size, overflowing end offset, or trailing
; unconsumed size makes the whole result an error.  Successful results preserve
; caller order.
(define-fun-rec build ((xs ChunkList)) BuildResult
  (ite ((_ is CNil) xs)
    (BSuccess TNil)
    (ite (unit-step-ok (chunk-base xs) (chunk-size-opt xs) (chunk-sd xs))
      (let ((rest (build (chunk-tail xs))))
        (ite ((_ is BSuccess) rest)
          (BSuccess (TCons (chunk-base xs) (size-val (chunk-size-opt xs)) (chunk-sd xs) (result-tuples rest)))
          BError))
      BError)))

; trailing-extra is the number of size entries left after the last chunk.
; Production accepts exactly when it is zero.
(define-fun build-with-trailing ((xs ChunkList) (trailing-extra Int)) BuildResult
  (let ((res (build xs)))
    (ite (and ((_ is BSuccess) res) (= trailing-extra 0)) res BError)))

(define-fun-rec chunks-accepted ((xs ChunkList)) Bool
  (ite ((_ is CNil) xs)
    true
    (and (unit-step-ok (chunk-base xs) (chunk-size-opt xs) (chunk-sd xs))
      (chunks-accepted (chunk-tail xs)))))

(define-fun-rec lenC ((xs ChunkList)) Int
  (ite ((_ is CNil) xs) 0 (+ 1 (lenC (chunk-tail xs)))))
(define-fun-rec lenT ((xs TupleList)) Int
  (ite ((_ is TNil) xs) 0 (+ 1 (lenT (tuple-tail xs)))))

(define-fun-rec nthC-base ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs) 0 (ite (= i 0) (chunk-base xs) (nthC-base (chunk-tail xs) (- i 1)))))
(define-fun-rec nthC-size ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs) 0 (ite (= i 0) (size-val (chunk-size-opt xs)) (nthC-size (chunk-tail xs) (- i 1)))))
(define-fun-rec nthC-sd ((xs ChunkList) (i Int)) Int
  (ite ((_ is CNil) xs) 0 (ite (= i 0) (chunk-sd xs) (nthC-sd (chunk-tail xs) (- i 1)))))
(define-fun-rec nthT-offset ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs) 0 (ite (= i 0) (tuple-offset xs) (nthT-offset (tuple-tail xs) (- i 1)))))
(define-fun-rec nthT-size ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs) 0 (ite (= i 0) (tuple-size xs) (nthT-size (tuple-tail xs) (- i 1)))))
(define-fun-rec nthT-sd ((xs TupleList) (i Int)) Int
  (ite ((_ is TNil) xs) 0 (ite (= i 0) (tuple-sd xs) (nthT-sd (tuple-tail xs) (- i 1)))))

(echo "accept-exact-complement")
(push)
(assert (not (forall ((xs ChunkList))
  (= ((_ is BSuccess) (build xs)) (chunks-accepted xs)))))
(check-sat)
(pop)

(echo "trailing-exact-complement")
(push)
(assert (not (forall ((xs ChunkList) (extra Int))
  (= ((_ is BSuccess) (build-with-trailing xs extra))
    (and (chunks-accepted xs) (= extra 0) (<= 0 extra))))))
(check-sat)
(pop)

(echo "exact-consumption-length")
(push)
(assert (not (forall ((xs ChunkList))
  (=> ((_ is BSuccess) (build xs))
    (= (lenT (result-tuples (build xs))) (lenC xs))))))
(check-sat)
(pop)

(echo "result-tuples-correspondence")
(push)
(assert (not (forall ((xs ChunkList))
  (=> ((_ is BSuccess) (build xs))
    (= (result-tuples (build xs)) (build-tuples xs))))))
(check-sat)
(pop)

(echo "ordered-concatenation")
(push)
(assert (not (forall ((pre ChunkList) (post ChunkList))
  (=> (and (chunks-accepted pre) (chunks-accepted post))
    (= (build-tuples (catC pre post))
      (catT (build-tuples pre) (build-tuples post)))))))
(check-sat)
(pop)

(echo "index-correspondence")
(push)
(assert (not (forall ((xs ChunkList) (i Int))
  (=> (and ((_ is BSuccess) (build xs)) (<= 0 i) (< i (lenC xs)))
    (and (= (nthT-offset (result-tuples (build xs)) i) (nthC-base xs i))
      (= (nthT-size (result-tuples (build xs)) i) (nthC-size xs i))
      (= (nthT-sd (result-tuples (build xs)) i) (nthC-sd xs i)))))))
(check-sat)
(pop)
