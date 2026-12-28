% SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
% SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

% Append to the inspection program. One model names one obligation
% and one witness. The caller supplies the four flags as facts.
#defined no_dispute/0.
#defined narrow/0.
#defined coupled/0.
#defined repeated/0.
:- no_dispute, file(1).
:- narrow, assume(8).
:- narrow, assume(16).
:- coupled, emit(0), not assume(4).
:- coupled, emit(1), not assume(1).
:- coupled, emit(2), not assume(2).
:- coupled, emit(3), not assume(8).
available(0).
available(1;2;4) :- repeated.
1 { obligation(Q) : available(Q) } 1.
:- obligation(Q), Q != 0, not assume(Q).
#show obligation/1.
