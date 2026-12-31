# A chat keeps one work folder for life

A chat works in `~/Lemnos` unless another folder is picked when it begins, and the folder never changes afterwards, because a harness resumes a session in the folder it started in. Chats may share a folder. A folder of its own for every chat was considered, but its main gain was folder comparison, which Lemnos does not do (ADR 0001).
