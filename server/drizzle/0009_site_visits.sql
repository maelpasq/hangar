CREATE TABLE `site_downloads` (
	`hour` integer NOT NULL,
	`os` text NOT NULL,
	`n` integer NOT NULL,
	PRIMARY KEY(`hour`, `os`)
);
--> statement-breakpoint
CREATE TABLE `site_visits` (
	`day` integer PRIMARY KEY NOT NULL,
	`visits` integer NOT NULL
);
