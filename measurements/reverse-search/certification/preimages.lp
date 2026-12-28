% SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
% SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

% Each stable model names one full source of the positive observation.
% The public inputs describe the inventory, interpretation and audit.
#const clear=0.
#const disputes=1.
#const coupled=0.
#const wide=1.
#const requirement=0.
#const audit=0.

1 { report; select; repeat; overlook } 1.
1 { original_only; attributed } 1.
{ standing; request; signature }.
{ manual; verify } :- wide=1.
:- standing, manual.
:- request, not signature.
allowed :- standing.
allowed :- request, signature.
allowed :- manual.
:- not allowed.

both :- select.
both :- overlook.
:- both, disputes=0.
:- both, clear=1.
:- repeat, original_only, not verify.
:- coupled=1, report, not signature.
:- coupled=1, select, not standing.
:- coupled=1, repeat, not request.
:- coupled=1, overlook, not manual.

:- requirement=1, not standing.
:- requirement=2, not request.
:- requirement=4, not signature.
:- audit=1, not report.
:- audit=2, not both.
:- audit=3, not repeat.

record(0,0) :- report.
record(1,1) :- select.
record(2,2) :- repeat.
record(3,1) :- overlook.
reading(0) :- attributed.
reading(1) :- original_only.
hypotheses(H) :- H = #sum { 1 : standing; 2 : request; 4 : signature; 8 : manual; 16 : verify }.
source(M,F,H,R) :- record(M,F), hypotheses(H), reading(R).
#show source/4.
