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


(echo "accepted-domain-witness")
(push)
(assert ((_ is BSuccess) (build (CCons 7 (SomeSize 3) 2 (CCons 20 (SomeSize 0) 65535 CNil)))))
(check-sat)
(pop)

(echo "missing-size-rejection-witness")
(push)
(assert ((_ is BError) (build (CCons 30 NoSize 1 CNil))))
(check-sat)
(pop)

(echo "overflow-rejection-witness")
(push)
(assert ((_ is BError) (build (CCons u64-max (SomeSize 1) 1 CNil))))
(check-sat)
(pop)

(echo "trailing-rejection-witness")
(push)
(assert ((_ is BError) (build-with-trailing CNil 1)))
(check-sat)
(pop)
