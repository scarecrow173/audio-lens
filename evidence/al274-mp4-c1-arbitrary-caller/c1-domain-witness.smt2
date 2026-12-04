(set-option :produce-models true)

(define-fun u64-max () Int 18446744073709551615)
(define-fun u32-max () Int 4294967295)
(define-fun in-u64 ((x Int)) Bool (and (<= 0 x) (<= x u64-max)))
(define-fun in-u32 ((x Int)) Bool (and (<= 0 x) (<= x u32-max)))
(define-fun chunk-ok ((base Int) (size Int)) Bool
  (and (in-u64 base) (in-u32 size) (<= (+ base size) u64-max)))

(declare-datatype ChunkList
  ((CNil)
   (CCons (chunk-base Int) (chunk-size Int) (chunk-sd Int) (chunk-tail ChunkList))))

(define-fun-rec chunks-valid ((xs ChunkList)) Bool
  (ite ((_ is CNil) xs)
    true
    (and (chunk-ok (chunk-base xs) (chunk-size xs)) (<= 1 (chunk-sd xs)) (<= (chunk-sd xs) u32-max) (chunks-valid (chunk-tail xs)))))

(echo "accepted-domain-witness")
(assert (chunks-valid (CCons 7 3 2 (CCons 20 0 65535 CNil))))
(check-sat)
