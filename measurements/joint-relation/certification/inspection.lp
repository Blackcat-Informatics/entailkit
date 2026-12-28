% SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
% SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

% One stable model selects one complete inspection witness.
#const clear=0.
cause(0..3).
1 { emit(M) : cause(M) } 1.
file(0) :- emit(0).
file(1) :- emit(1).
file(2) :- emit(2).
file(1) :- emit(3).
1 { reading(0); reading(1) } 1.

price(1,2). price(2,1). price(4,1). price(8,3). price(16,1).
{ assume(A) : price(A,_) }.
:- assume(1), assume(8).
:- assume(2), not assume(4).
authority :- assume(1).
authority :- assume(8).
authority :- assume(2), assume(4).
support :- file(0).
support :- file(1).
support :- file(2), reading(0).
support :- file(2), assume(16).
opposition :- file(1).
visible :- support, authority.
:- not visible.
:- clear=1, opposition.
signs(3) :- support, opposition.
signs(1) :- support, not opposition.

mask(H) :- H = #sum { A : assume(A) }.
cost(C) :- C = #sum { W,A : assume(A), price(A,W) }.
witness(M,S,H,R,P,C) :- emit(M), file(S), mask(H), reading(R), signs(P), cost(C).
#show witness/6.
