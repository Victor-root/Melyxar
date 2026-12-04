-- Where a device was last reached from, as the server saw it: the address of
-- the connection, or the one a proxy nearby passed on. Written when the device
-- signs in and again whenever it is seen from somewhere else, and read by the
-- administration, which is where somebody looks to know who is on the server.
ALTER TABLE devices ADD COLUMN address TEXT;
